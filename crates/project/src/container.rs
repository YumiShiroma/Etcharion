//! The encrypted project container (v7 file, container versions 1 and 2).
//!
//! The v6 ZIP archive is still the payload, but it is never written in the
//! clear. The outer file is an authenticated header followed by
//! XChaCha20-Poly1305 frames of at most 64 KiB of compressed archive bytes and
//! a terminal frame that carries the plaintext length. The header carries no
//! project name, member name or payload byte.
//!
//! Container version 2 has one or more key slots:
//!
//! - a device-key slot wraps the random 256-bit file key with the installation
//!   key, so the owner's normal save opens without asking for a password;
//! - a password slot derives a 256-bit wrapping key with Argon2id (a random
//!   16-byte salt, 64 MiB of memory, three passes, one lane) and wraps the same
//!   file key, so a shared copy opens on another installation with the
//!   passphrase alone.
//!
//! Version 1 (a single device-key slot) is still read. Every slot nonce is
//! random; every data-frame nonce is the random 16-byte prefix plus the frame
//! index (the terminal frame uses the reserved index `u64::MAX`); the whole
//! header is authenticated as associated data. A changed header, a wrong key or
//! password, a reordered or truncated frame, or trailing bytes are refused.

use std::io::{self, Read, Seek, SeekFrom, Write};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Key, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

/// The first eight bytes of every encrypted project file.
pub(crate) const MAGIC: [u8; 8] = *b"ETCHIO7\0";
/// Container version written by this build.
const CONTAINER_VERSION: u16 = 2;
/// The original single-device-slot container, still readable.
const CONTAINER_VERSION_V1: u16 = 1;
/// Slot kind: the random file key encrypted with the installation key.
const WRAP_DEVICE_KEY: u16 = 1;
/// Slot kind: the random file key encrypted with an Argon2id-derived key.
const WRAP_PASSWORD: u16 = 2;
/// Largest number of key slots a header may carry.
const MAX_SLOTS: usize = 4;
/// Plaintext bytes in one encrypted data frame.
const CHUNK: usize = 64 * 1024;
/// Poly1305 authentication tag length.
const TAG: usize = 16;
/// A full data frame: 4-byte length, `CHUNK` bytes, 16-byte tag.
const CHUNK_FRAME: u64 = 4 + CHUNK as u64 + TAG as u64;
/// Terminal frame: 4-byte length (always 8), 8-byte total length and a tag.
const TERMINAL_FRAME: u64 = 4 + 8 + TAG as u64;
/// Nonce index reserved for the terminal frame; data frames start at zero.
const TERMINAL_INDEX: u64 = u64::MAX;
/// Fixed part before the v2 key slots: magic, version, flags, count, reserved.
const V2_PREFIX_LEN: usize = 16;
/// A device-key slot: kind, 24-byte nonce and 48-byte wrapped key.
const DEVICE_SLOT_LEN: usize = 2 + 24 + 48;
/// Extra bytes a password slot carries: salt, memory, passes and lanes.
const PASSWORD_KDF_LEN: usize = 16 + 4 + 4 + 4;
/// Password KDF defaults written for new shared copies.
const KDF_MEMORY_KIB: u32 = 64 * 1024;
const KDF_PASSES: u32 = 3;
const KDF_LANES: u32 = 1;
/// Bounds accepted from a file, so a hostile header cannot ask for gigabytes.
const KDF_MEMORY_MIN_KIB: u32 = 8 * 1024;
const KDF_MEMORY_MAX_KIB: u32 = 256 * 1024;
const KDF_PASSES_MAX: u32 = 10;
const KDF_LANES_MAX: u32 = 4;

/// The installation's 256-bit key.
pub(crate) type DeviceKey = [u8; 32];

/// Which key wraps the file key of a newly written container.
pub(crate) struct Protection<'a> {
    /// Installation key slot, when the owner's own installation may open it.
    pub(crate) device_key: Option<&'a DeviceKey>,
    /// Password slot, when a shared copy may be opened elsewhere by password.
    pub(crate) password: Option<&'a str>,
    /// Recovery password slot, using a key already derived on this installation.
    pub(crate) recovery: Option<&'a RecoveryKey>,
}

/// Why an encrypted container could not be unlocked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum UnlockError {
    /// A password slot is present and the caller supplied no password.
    PasswordRequired,
    /// The supplied password did not unwrap the file key.
    WrongPassword,
    /// The header or the slot material is damaged or from an unknown format.
    Damaged(String),
}

impl std::fmt::Display for UnlockError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PasswordRequired => formatter.write_str("this project is password-protected"),
            Self::WrongPassword => formatter.write_str("wrong password"),
            Self::Damaged(message) => formatter.write_str(message),
        }
    }
}

/// Whether these bytes begin with the encrypted container magic.
pub(crate) fn is_container(prefix: &[u8]) -> bool {
    prefix.len() >= MAGIC.len() && prefix[..MAGIC.len()] == MAGIC
}

/// A writer that encrypts every byte written to it into a container.
pub(crate) struct EncryptedWriter<W: Write> {
    inner: W,
    cipher: XChaCha20Poly1305,
    header: Vec<u8>,
    prefix: [u8; 16],
    buffer: Vec<u8>,
    chunks: u64,
    written: u64,
}

impl<W: Write> EncryptedWriter<W> {
    /// Writes the header and prepares the frame key from the chosen slots.
    pub(crate) fn new(mut inner: W, protection: Protection<'_>) -> Result<Self, String> {
        if protection.device_key.is_none()
            && protection.password.is_none()
            && protection.recovery.is_none()
        {
            return Err("a project needs a device key or a password".to_owned());
        }
        if protection.password.is_some() && protection.recovery.is_some() {
            return Err("a project cannot carry two password slots from one write".to_owned());
        }
        let file_key = random_key()?;
        let prefix = random_array::<16>()?;
        let mut slots = Vec::new();
        if let Some(device_key) = protection.device_key {
            let nonce = random_array::<24>()?;
            let wrapped = wrap_file_key(
                device_key,
                CONTAINER_VERSION,
                WRAP_DEVICE_KEY,
                &nonce,
                None,
                &prefix,
                &file_key,
            )?;
            slots.push(Slot {
                kind: WRAP_DEVICE_KEY,
                nonce,
                wrapped,
                kdf: None,
            });
        }
        if let Some(password) = protection.password {
            let kdf = KdfParams::fresh()?;
            let wrapping_key = derive_password_key(password, &kdf)?;
            slots.push(password_slot(&wrapping_key, kdf, &prefix, &file_key)?);
        }
        if let Some(recovery) = protection.recovery {
            slots.push(password_slot(
                &recovery.wrapping_key,
                recovery.kdf,
                &prefix,
                &file_key,
            )?);
        }
        if slots.len() > MAX_SLOTS {
            return Err("the project has too many key slots".to_owned());
        }

        let mut header = Vec::with_capacity(
            V2_PREFIX_LEN + slots.len() * (DEVICE_SLOT_LEN + PASSWORD_KDF_LEN) + 16,
        );
        header.extend_from_slice(&MAGIC);
        header.extend_from_slice(&CONTAINER_VERSION.to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes());
        header.extend_from_slice(&(slots.len() as u16).to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes());
        for slot in &slots {
            header.extend_from_slice(&slot.kind.to_le_bytes());
            header.extend_from_slice(&slot.nonce);
            header.extend_from_slice(&slot.wrapped);
            if let Some(kdf) = &slot.kdf {
                header.extend_from_slice(&kdf.salt);
                header.extend_from_slice(&kdf.m_cost.to_le_bytes());
                header.extend_from_slice(&kdf.t_cost.to_le_bytes());
                header.extend_from_slice(&kdf.p_cost.to_le_bytes());
            }
        }
        header.extend_from_slice(&prefix);

        inner
            .write_all(&header)
            .map_err(|error| format!("cannot write the project header: {error}"))?;
        Ok(Self {
            inner,
            cipher: cipher_for(&file_key)?,
            header,
            prefix,
            buffer: Vec::with_capacity(CHUNK),
            chunks: 0,
            written: 0,
        })
    }

    /// Finishes the terminal frame and returns the underlying writer.
    pub(crate) fn finish(mut self) -> Result<W, String> {
        if !self.buffer.is_empty() {
            self.flush_chunk()?;
        }
        let total = self.written.to_le_bytes();
        let frame = encrypt_frame(
            &self.cipher,
            &self.header,
            &self.prefix,
            TERMINAL_INDEX,
            &total,
        )?;
        self.inner
            .write_all(&8u32.to_le_bytes())
            .and_then(|()| self.inner.write_all(&frame))
            .and_then(|()| self.inner.flush())
            .map_err(|error| format!("cannot write the project trailer: {error}"))?;
        Ok(self.inner)
    }

    fn flush_chunk(&mut self) -> Result<(), String> {
        let frame = encrypt_frame(
            &self.cipher,
            &self.header,
            &self.prefix,
            self.chunks,
            &self.buffer,
        )?;
        let length = u32::try_from(self.buffer.len())
            .map_err(|_| "project chunk is too large".to_owned())?
            .to_le_bytes();
        self.inner
            .write_all(&length)
            .and_then(|()| self.inner.write_all(&frame))
            .map_err(|error| format!("cannot write a project chunk: {error}"))?;
        self.written += self.buffer.len() as u64;
        self.buffer.clear();
        self.chunks += 1;
        Ok(())
    }
}

impl<W: Write> Write for EncryptedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut consumed = 0;
        while consumed < bytes.len() {
            let room = CHUNK - self.buffer.len();
            let take = room.min(bytes.len() - consumed);
            self.buffer
                .extend_from_slice(&bytes[consumed..consumed + take]);
            consumed += take;
            if self.buffer.len() == CHUNK {
                self.flush_chunk().map_err(io::Error::other)?;
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// A seekable reader over the decrypted payload of a container.
pub(crate) struct EncryptedReader<R: Read + Seek> {
    inner: R,
    cipher: XChaCha20Poly1305,
    header: Vec<u8>,
    prefix: [u8; 16],
    total_len: u64,
    pos: u64,
    cache_index: Option<u64>,
    cache: Vec<u8>,
}

impl<R: Read + Seek> EncryptedReader<R> {
    /// Reads and authenticates the header, unlocks the file key and checks the
    /// terminal frame.
    pub(crate) fn new(
        mut inner: R,
        device_key: Option<&DeviceKey>,
        password: Option<&str>,
    ) -> Result<Self, UnlockError> {
        let header = parse_header(&mut inner)?;
        let cipher = unlock(&header, device_key, password)?;
        let file_len = inner
            .seek(SeekFrom::End(0))
            .map_err(|error| damaged(format!("cannot read the project size: {error}")))?;
        let header_len = header.raw.len() as u64;
        if file_len < header_len + TERMINAL_FRAME {
            return Err(damaged("the project file is truncated"));
        }
        inner
            .seek(SeekFrom::Start(file_len - TERMINAL_FRAME))
            .map_err(|error| damaged(format!("cannot seek in the project file: {error}")))?;
        let mut terminal = [0u8; TERMINAL_FRAME as usize];
        inner
            .read_exact(&mut terminal)
            .map_err(|_| damaged("the project trailer is missing"))?;
        if u32::from_le_bytes([terminal[0], terminal[1], terminal[2], terminal[3]]) != 8 {
            return Err(damaged("the project trailer is malformed"));
        }
        let total = decrypt_frame(
            &cipher,
            &header.raw,
            &header.prefix,
            TERMINAL_INDEX,
            &terminal[4..],
        )
        .map_err(|_| damaged("the project file is damaged or truncated"))?;
        let total_len = u64::from_le_bytes(
            total
                .as_slice()
                .try_into()
                .map_err(|_| damaged("the project trailer is malformed"))?,
        );
        let expected = expected_file_len(total_len, header_len).map_err(UnlockError::Damaged)?;
        if expected != file_len {
            return Err(damaged(
                "the project file is truncated or has trailing bytes",
            ));
        }
        Ok(Self {
            inner,
            cipher,
            header: header.raw,
            prefix: header.prefix,
            total_len,
            pos: 0,
            cache_index: None,
            cache: Vec::with_capacity(CHUNK),
        })
    }

    fn load_chunk(&mut self, index: u64) -> io::Result<()> {
        let start = index
            .checked_mul(CHUNK as u64)
            .ok_or_else(|| invalid("project chunk index overflow"))?;
        if start >= self.total_len {
            return Err(invalid("project chunk is past the end"));
        }
        let expected = (self.total_len - start).min(CHUNK as u64) as usize;
        let offset = (self.header.len() as u64)
            .checked_add(
                index
                    .checked_mul(CHUNK_FRAME)
                    .ok_or_else(|| invalid("project chunk offset overflow"))?,
            )
            .ok_or_else(|| invalid("project chunk offset overflow"))?;
        self.inner.seek(SeekFrom::Start(offset))?;
        let mut length = [0u8; 4];
        self.inner.read_exact(&mut length)?;
        let declared = u32::from_le_bytes(length) as usize;
        if declared != expected {
            return Err(invalid("project chunk length does not match its index"));
        }
        let mut frame = vec![0u8; expected + TAG];
        self.inner.read_exact(&mut frame)?;
        let plain = decrypt_frame(&self.cipher, &self.header, &self.prefix, index, &frame)
            .map_err(|_| invalid("project chunk failed authentication"))?;
        if plain.len() != expected {
            return Err(invalid("project chunk has the wrong plaintext length"));
        }
        self.cache = plain;
        self.cache_index = Some(index);
        Ok(())
    }
}

impl<R: Read + Seek> Read for EncryptedReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() || self.pos >= self.total_len {
            return Ok(0);
        }
        let index = self.pos / CHUNK as u64;
        if self.cache_index != Some(index) {
            self.load_chunk(index)?;
        }
        let within = (self.pos % CHUNK as u64) as usize;
        let available = self.cache.len().saturating_sub(within);
        let take = buf.len().min(available);
        buf[..take].copy_from_slice(&self.cache[within..within + take]);
        self.pos += take as u64;
        Ok(take)
    }
}

impl<R: Read + Seek> Seek for EncryptedReader<R> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let target: i128 = match from {
            SeekFrom::Start(offset) => i128::from(offset),
            SeekFrom::End(offset) => i128::from(self.total_len) + i128::from(offset),
            SeekFrom::Current(offset) => i128::from(self.pos) + i128::from(offset),
        };
        if target < 0 || target > i128::from(self.total_len) {
            return Err(invalid("seek is outside the project payload"));
        }
        self.pos = target as u64;
        Ok(self.pos)
    }
}

struct ParsedHeader {
    raw: Vec<u8>,
    version: u16,
    prefix: [u8; 16],
    slots: Vec<Slot>,
}

struct Slot {
    kind: u16,
    nonce: [u8; 24],
    wrapped: [u8; 48],
    kdf: Option<KdfParams>,
}

#[derive(Clone, Copy)]
struct KdfParams {
    salt: [u8; 16],
    m_cost: u32,
    t_cost: u32,
    p_cost: u32,
}

impl KdfParams {
    fn fresh() -> Result<Self, String> {
        Ok(Self {
            salt: random_array::<16>()?,
            m_cost: KDF_MEMORY_KIB,
            t_cost: KDF_PASSES,
            p_cost: KDF_LANES,
        })
    }

    fn validate(&self) -> Result<(), String> {
        if !(KDF_MEMORY_MIN_KIB..=KDF_MEMORY_MAX_KIB).contains(&self.m_cost)
            || self.t_cost == 0
            || self.t_cost > KDF_PASSES_MAX
            || self.p_cost == 0
            || self.p_cost > KDF_LANES_MAX
        {
            return Err("the project uses unsupported password KDF parameters".to_owned());
        }
        Ok(())
    }
}

/// The installation-side material for a recovery password slot.
///
/// The password itself is never stored: the key is derived with Argon2id on
/// the first set, and later saves reuse the same salt, parameters and derived
/// wrapping key to wrap each new random file key. A file written with it still
/// opens on another installation by deriving the same key from the password
/// and the salt stored in the file header. The bytes are stored in the user's
/// configuration folder beside `project.key` with owner-only permissions.
#[derive(Clone)]
pub(crate) struct RecoveryKey {
    wrapping_key: [u8; 32],
    kdf: KdfParams,
}

impl RecoveryKey {
    const MAGIC: &'static [u8; 8] = b"ETCHRKEY";
    const FORMAT_VERSION: u16 = 1;
    const BYTES: usize = 8 + 2 + 16 + 4 + 4 + 4 + 32;

    /// Derives a fresh recovery key and salt from `password`.
    pub(crate) fn from_password(password: &str) -> Result<Self, String> {
        let kdf = KdfParams::fresh()?;
        let wrapping_key = derive_password_key(password, &kdf)?;
        Ok(Self { wrapping_key, kdf })
    }

    /// Serialises the key material for the installation sidecar.
    pub(crate) fn to_bytes(&self) -> [u8; Self::BYTES] {
        let mut out = [0u8; Self::BYTES];
        out[..8].copy_from_slice(Self::MAGIC);
        out[8..10].copy_from_slice(&Self::FORMAT_VERSION.to_le_bytes());
        out[10..26].copy_from_slice(&self.kdf.salt);
        out[26..30].copy_from_slice(&self.kdf.m_cost.to_le_bytes());
        out[30..34].copy_from_slice(&self.kdf.t_cost.to_le_bytes());
        out[34..38].copy_from_slice(&self.kdf.p_cost.to_le_bytes());
        out[38..70].copy_from_slice(&self.wrapping_key);
        out
    }

    /// Parses and validates the installation sidecar.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != Self::BYTES {
            return Err(format!(
                "recovery key is {} bytes instead of {}",
                bytes.len(),
                Self::BYTES
            ));
        }
        if &bytes[..8] != Self::MAGIC
            || u16::from_le_bytes([bytes[8], bytes[9]]) != Self::FORMAT_VERSION
        {
            return Err("not a supported Etcharion recovery key".to_owned());
        }
        let mut salt = [0u8; 16];
        salt.copy_from_slice(&bytes[10..26]);
        let kdf = KdfParams {
            salt,
            m_cost: u32::from_le_bytes([bytes[26], bytes[27], bytes[28], bytes[29]]),
            t_cost: u32::from_le_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]),
            p_cost: u32::from_le_bytes([bytes[34], bytes[35], bytes[36], bytes[37]]),
        };
        kdf.validate()?;
        let mut wrapping_key = [0u8; 32];
        wrapping_key.copy_from_slice(&bytes[38..70]);
        Ok(Self { wrapping_key, kdf })
    }
}

fn parse_header<R: Read>(reader: &mut R) -> Result<ParsedHeader, UnlockError> {
    let mut fixed = [0u8; V2_PREFIX_LEN];
    reader
        .read_exact(&mut fixed)
        .map_err(|_| damaged("the project file is too short to be an encrypted project"))?;
    if fixed[..MAGIC.len()] != MAGIC {
        return Err(damaged("the project container magic is wrong"));
    }
    let version = u16::from_le_bytes([fixed[8], fixed[9]]);
    if u16::from_le_bytes([fixed[10], fixed[11]]) != 0 {
        return Err(damaged("the project header uses an unsupported option"));
    }
    match version {
        CONTAINER_VERSION_V1 => parse_v1_header(reader, fixed),
        CONTAINER_VERSION => parse_v2_header(reader, fixed),
        other => Err(damaged(format!(
            "unsupported encrypted project version {other}; this build reads {CONTAINER_VERSION}"
        ))),
    }
}

fn parse_v1_header<R: Read>(
    reader: &mut R,
    fixed: [u8; V2_PREFIX_LEN],
) -> Result<ParsedHeader, UnlockError> {
    if u16::from_le_bytes([fixed[12], fixed[13]]) != WRAP_DEVICE_KEY
        || u16::from_le_bytes([fixed[14], fixed[15]]) != 0
    {
        return Err(damaged("the project header uses an unsupported option"));
    }
    let mut rest = [0u8; 24 + 48 + 16];
    reader
        .read_exact(&mut rest)
        .map_err(|_| damaged("the project header is truncated"))?;
    let mut raw = Vec::with_capacity(V2_PREFIX_LEN + rest.len());
    raw.extend_from_slice(&fixed);
    raw.extend_from_slice(&rest);
    let nonce = rest[..24]
        .try_into()
        .map_err(|_| damaged("the project header is malformed"))?;
    let wrapped = rest[24..72]
        .try_into()
        .map_err(|_| damaged("the project header is malformed"))?;
    let prefix = rest[72..88]
        .try_into()
        .map_err(|_| damaged("the project header is malformed"))?;
    Ok(ParsedHeader {
        raw,
        version: CONTAINER_VERSION_V1,
        prefix,
        slots: vec![Slot {
            kind: WRAP_DEVICE_KEY,
            nonce,
            wrapped,
            kdf: None,
        }],
    })
}

fn parse_v2_header<R: Read>(
    reader: &mut R,
    fixed: [u8; V2_PREFIX_LEN],
) -> Result<ParsedHeader, UnlockError> {
    if u16::from_le_bytes([fixed[14], fixed[15]]) != 0 {
        return Err(damaged("the project header uses an unsupported option"));
    }
    let count = usize::from(u16::from_le_bytes([fixed[12], fixed[13]]));
    if count == 0 || count > MAX_SLOTS {
        return Err(damaged(
            "the project header has an unsupported key slot count",
        ));
    }
    let mut raw = fixed.to_vec();
    let mut slots = Vec::with_capacity(count);
    for _ in 0..count {
        let mut head = [0u8; DEVICE_SLOT_LEN];
        reader
            .read_exact(&mut head)
            .map_err(|_| damaged("the project key slot is truncated"))?;
        raw.extend_from_slice(&head);
        let kind = u16::from_le_bytes([head[0], head[1]]);
        let nonce = head[2..26]
            .try_into()
            .map_err(|_| damaged("the project key slot is malformed"))?;
        let wrapped = head[26..74]
            .try_into()
            .map_err(|_| damaged("the project key slot is malformed"))?;
        let kdf = match kind {
            WRAP_DEVICE_KEY => None,
            WRAP_PASSWORD => {
                let mut params = [0u8; PASSWORD_KDF_LEN];
                reader
                    .read_exact(&mut params)
                    .map_err(|_| damaged("the project password slot is truncated"))?;
                raw.extend_from_slice(&params);
                let kdf = KdfParams {
                    salt: params[..16]
                        .try_into()
                        .map_err(|_| damaged("the project password slot is malformed"))?,
                    m_cost: u32::from_le_bytes([params[16], params[17], params[18], params[19]]),
                    t_cost: u32::from_le_bytes([params[20], params[21], params[22], params[23]]),
                    p_cost: u32::from_le_bytes([params[24], params[25], params[26], params[27]]),
                };
                kdf.validate().map_err(UnlockError::Damaged)?;
                Some(kdf)
            }
            _ => return Err(damaged("the project header has an unknown key slot")),
        };
        slots.push(Slot {
            kind,
            nonce,
            wrapped,
            kdf,
        });
    }
    let mut prefix = [0u8; 16];
    reader
        .read_exact(&mut prefix)
        .map_err(|_| damaged("the project header is truncated"))?;
    raw.extend_from_slice(&prefix);
    Ok(ParsedHeader {
        raw,
        version: CONTAINER_VERSION,
        prefix,
        slots,
    })
}

fn unlock(
    header: &ParsedHeader,
    device_key: Option<&DeviceKey>,
    password: Option<&str>,
) -> Result<XChaCha20Poly1305, UnlockError> {
    let has_password = header.slots.iter().any(|slot| slot.kind == WRAP_PASSWORD);
    if let Some(password) = password {
        let mut saw_password = false;
        for slot in header
            .slots
            .iter()
            .filter(|slot| slot.kind == WRAP_PASSWORD)
        {
            saw_password = true;
            let Some(kdf) = slot.kdf.as_ref() else {
                continue;
            };
            let key = derive_password_key(password, kdf).map_err(UnlockError::Damaged)?;
            if let Some(file_key) = unwrap_slot(header, slot, &key) {
                return cipher_for(&file_key).map_err(UnlockError::Damaged);
            }
        }
        if saw_password {
            return Err(UnlockError::WrongPassword);
        }
    }
    if let Some(device_key) = device_key {
        for slot in header
            .slots
            .iter()
            .filter(|slot| slot.kind == WRAP_DEVICE_KEY)
        {
            if let Some(file_key) = unwrap_slot(header, slot, device_key) {
                return cipher_for(&file_key).map_err(UnlockError::Damaged);
            }
        }
    }
    if has_password {
        if password.is_some() {
            return Err(UnlockError::WrongPassword);
        }
        return Err(UnlockError::PasswordRequired);
    }
    Err(damaged(
        "cannot unlock the project: the file is damaged or belongs to another Etcharion installation",
    ))
}

fn password_slot(
    wrapping_key: &[u8; 32],
    kdf: KdfParams,
    prefix: &[u8; 16],
    file_key: &[u8; 32],
) -> Result<Slot, String> {
    let nonce = random_array::<24>()?;
    let wrapped = wrap_file_key(
        wrapping_key,
        CONTAINER_VERSION,
        WRAP_PASSWORD,
        &nonce,
        Some(&kdf),
        prefix,
        file_key,
    )?;
    Ok(Slot {
        kind: WRAP_PASSWORD,
        nonce,
        wrapped,
        kdf: Some(kdf),
    })
}

fn wrap_file_key(
    wrapping_key: &[u8; 32],
    version: u16,
    kind: u16,
    nonce: &[u8; 24],
    kdf: Option<&KdfParams>,
    prefix: &[u8; 16],
    file_key: &[u8; 32],
) -> Result<[u8; 48], String> {
    let aad = slot_wrap_aad(version, kind, nonce, kdf, prefix);
    let wrapped = cipher_for(wrapping_key)?
        .encrypt(
            &xnonce(nonce)?,
            Payload {
                msg: file_key,
                aad: &aad,
            },
        )
        .map_err(|_| "cannot encrypt the project key".to_owned())?;
    wrapped
        .try_into()
        .map_err(|_| "the wrapped project key has an unexpected length".to_owned())
}

fn unwrap_slot(header: &ParsedHeader, slot: &Slot, wrapping_key: &[u8; 32]) -> Option<[u8; 32]> {
    let cipher = cipher_for(wrapping_key).ok()?;
    let aad = slot_wrap_aad(
        header.version,
        slot.kind,
        &slot.nonce,
        slot.kdf.as_ref(),
        &header.prefix,
    );
    let plain = cipher
        .decrypt(
            &xnonce(&slot.nonce).ok()?,
            Payload {
                msg: &slot.wrapped,
                aad: &aad,
            },
        )
        .ok()?;
    plain.try_into().ok()
}

fn slot_wrap_aad(
    version: u16,
    kind: u16,
    nonce: &[u8; 24],
    kdf: Option<&KdfParams>,
    prefix: &[u8; 16],
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(72 + PASSWORD_KDF_LEN);
    aad.extend_from_slice(&MAGIC);
    aad.extend_from_slice(&version.to_le_bytes());
    aad.extend_from_slice(&0u16.to_le_bytes());
    aad.extend_from_slice(&kind.to_le_bytes());
    aad.extend_from_slice(&0u16.to_le_bytes());
    aad.extend_from_slice(nonce);
    if let Some(kdf) = kdf {
        aad.extend_from_slice(&kdf.salt);
        aad.extend_from_slice(&kdf.m_cost.to_le_bytes());
        aad.extend_from_slice(&kdf.t_cost.to_le_bytes());
        aad.extend_from_slice(&kdf.p_cost.to_le_bytes());
    }
    aad.extend_from_slice(prefix);
    aad
}

fn derive_password_key(password: &str, kdf: &KdfParams) -> Result<[u8; 32], String> {
    kdf.validate()?;
    let params = Params::new(kdf.m_cost, kdf.t_cost, kdf.p_cost, Some(32))
        .map_err(|error| format!("invalid password KDF parameters: {error}"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon
        .hash_password_into(password.as_bytes(), &kdf.salt, &mut key)
        .map_err(|error| format!("cannot derive the project key: {error}"))?;
    Ok(key)
}

fn random_array<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|error| format!("cannot get random bytes: {error}"))?;
    Ok(bytes)
}

fn random_key() -> Result<[u8; 32], String> {
    random_array::<32>()
}

fn xnonce(bytes: &[u8; 24]) -> Result<XNonce, String> {
    bytes
        .as_slice()
        .try_into()
        .map_err(|_| "the frame nonce has the wrong length".to_owned())
}

fn cipher_for(key: &[u8; 32]) -> Result<XChaCha20Poly1305, String> {
    let key: Key<XChaCha20Poly1305> = key
        .as_slice()
        .try_into()
        .map_err(|_| "the project key has the wrong length".to_owned())?;
    Ok(XChaCha20Poly1305::new(&key))
}

fn frame_nonce(prefix: &[u8; 16], index: u64) -> [u8; 24] {
    let mut nonce = [0u8; 24];
    nonce[..16].copy_from_slice(prefix);
    nonce[16..].copy_from_slice(&index.to_be_bytes());
    nonce
}

fn frame_aad(header: &[u8], index: u64, len: usize) -> Vec<u8> {
    let mut aad = Vec::with_capacity(header.len() + 12);
    aad.extend_from_slice(header);
    aad.extend_from_slice(&index.to_be_bytes());
    aad.extend_from_slice(&(len as u32).to_be_bytes());
    aad
}

fn encrypt_frame(
    cipher: &XChaCha20Poly1305,
    header: &[u8],
    prefix: &[u8; 16],
    index: u64,
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    let nonce = frame_nonce(prefix, index);
    let aad = frame_aad(header, index, plaintext.len());
    cipher
        .encrypt(
            &xnonce(&nonce)?,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| "cannot encrypt a project chunk".to_owned())
}

fn decrypt_frame(
    cipher: &XChaCha20Poly1305,
    header: &[u8],
    prefix: &[u8; 16],
    index: u64,
    ciphertext: &[u8],
) -> Result<Vec<u8>, String> {
    let plain_len = ciphertext
        .len()
        .checked_sub(TAG)
        .ok_or_else(|| "the encrypted frame is too short".to_owned())?;
    let nonce = frame_nonce(prefix, index);
    let aad = frame_aad(header, index, plain_len);
    cipher
        .decrypt(
            &xnonce(&nonce)?,
            Payload {
                msg: ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| "the encrypted frame failed authentication".to_owned())
}

fn expected_file_len(total_len: u64, header_len: u64) -> Result<u64, String> {
    let full = total_len / CHUNK as u64;
    let rest = total_len % CHUNK as u64;
    let mut expected = header_len;
    expected = expected
        .checked_add(
            full.checked_mul(CHUNK_FRAME)
                .ok_or_else(|| "the project size is too large".to_owned())?,
        )
        .ok_or_else(|| "the project size is too large".to_owned())?;
    if rest > 0 {
        expected = expected
            .checked_add(4 + rest + TAG as u64)
            .ok_or_else(|| "the project size is too large".to_owned())?;
    }
    expected
        .checked_add(TERMINAL_FRAME)
        .ok_or_else(|| "the project size is too large".to_owned())
}

fn damaged(message: impl Into<String>) -> UnlockError {
    UnlockError::Damaged(message.into())
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
#[path = "container_tests.rs"]
mod tests;
