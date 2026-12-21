//! The version 7 encrypted project container.
//!
//! The v6 ZIP archive is still the payload, but it is never written in the
//! clear. The outer file is a small authenticated header followed by
//! XChaCha20-Poly1305 frames of at most 64 KiB of compressed archive bytes and
//! a terminal frame that carries the plaintext length. The header holds a
//! random 256-bit file key wrapped by the installation's device key, a random
//! wrap nonce and the 16-byte prefix of the chunk nonces; it carries no project
//! name, member name or any other content. Every chunk nonce is the prefix plus
//! the chunk index, the terminal frame uses the reserved index `u64::MAX`, and
//! the whole header is authenticated as associated data, so a changed header,
//! a reordered or truncated chunk, or a missing terminal frame is refused.
//!
//! [`EncryptedReader`] implements `Read + Seek` over the decrypted stream, so
//! the existing ZIP guard and every archive limit keep applying to the
//! plaintext exactly as they did for a v6 file.

use std::io::{self, Read, Seek, SeekFrom, Write};

use chacha20poly1305::aead::{Aead, Key, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

/// The first eight bytes of every encrypted project file.
pub(crate) const MAGIC: [u8; 8] = *b"ETCHIO7\0";
/// Container version written by this build.
const CONTAINER_VERSION: u16 = 1;
/// Wrap method: the random file key is encrypted with the installation key.
const WRAP_DEVICE_KEY: u16 = 1;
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

const OFF_VERSION: usize = 8;
const OFF_FLAGS: usize = 10;
const OFF_WRAP_KIND: usize = 12;
const OFF_RESERVED: usize = 14;
const OFF_WRAP_NONCE: usize = 16;
const OFF_WRAPPED_KEY: usize = 40;
const OFF_PREFIX: usize = 88;
const HEADER_LEN: usize = 104;
const WRAP_AAD_LEN: usize = 56;

type Header = [u8; HEADER_LEN];
type DeviceKey = [u8; 32];

/// Whether these bytes begin with the encrypted container magic.
pub(crate) fn is_container(prefix: &[u8]) -> bool {
    prefix.len() >= MAGIC.len() && prefix[..MAGIC.len()] == MAGIC
}

/// A writer that encrypts every byte written to it into a v7 container.
pub(crate) struct EncryptedWriter<W: Write> {
    inner: W,
    cipher: XChaCha20Poly1305,
    header: Header,
    prefix: [u8; 16],
    buffer: Vec<u8>,
    chunks: u64,
    written: u64,
}

impl<W: Write> EncryptedWriter<W> {
    /// Writes the header and prepares the frame key from `device_key`.
    pub(crate) fn new(mut inner: W, device_key: &DeviceKey) -> Result<Self, String> {
        let file_key = random_key()?;
        let wrap_nonce = random_array::<24>()?;
        let prefix = random_array::<16>()?;

        let cipher = cipher_for(device_key)?;
        let wrap_aad = wrap_aad_parts(CONTAINER_VERSION, WRAP_DEVICE_KEY, &wrap_nonce, &prefix);
        let wrapped = cipher
            .encrypt(
                &xnonce(&wrap_nonce)?,
                Payload {
                    msg: &file_key,
                    aad: &wrap_aad,
                },
            )
            .map_err(|_| "cannot encrypt the project key".to_owned())?;
        if wrapped.len() != 32 + TAG {
            return Err("the wrapped project key has an unexpected length".to_owned());
        }

        let mut header = [0u8; HEADER_LEN];
        header[..MAGIC.len()].copy_from_slice(&MAGIC);
        header[OFF_VERSION..OFF_VERSION + 2].copy_from_slice(&CONTAINER_VERSION.to_le_bytes());
        header[OFF_WRAP_KIND..OFF_WRAP_KIND + 2].copy_from_slice(&WRAP_DEVICE_KEY.to_le_bytes());
        header[OFF_WRAP_NONCE..OFF_WRAP_NONCE + 24].copy_from_slice(&wrap_nonce);
        header[OFF_WRAPPED_KEY..OFF_WRAPPED_KEY + 32 + TAG].copy_from_slice(&wrapped);
        header[OFF_PREFIX..OFF_PREFIX + 16].copy_from_slice(&prefix);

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
        let mut length = [0u8; 4];
        length.copy_from_slice(&8u32.to_le_bytes());
        self.inner
            .write_all(&length)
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

/// A seekable reader over the decrypted payload of a v7 container.
pub(crate) struct EncryptedReader<R: Read + Seek> {
    inner: R,
    cipher: XChaCha20Poly1305,
    header: Header,
    prefix: [u8; 16],
    total_len: u64,
    pos: u64,
    cache_index: Option<u64>,
    cache: Vec<u8>,
}

impl<R: Read + Seek> EncryptedReader<R> {
    /// Reads and authenticates the header and terminal frame of `inner`.
    pub(crate) fn new(mut inner: R, device_key: &DeviceKey) -> Result<Self, String> {
        let mut header = [0u8; HEADER_LEN];
        inner
            .read_exact(&mut header)
            .map_err(|_| "the project file is too short to be an encrypted project".to_owned())?;
        if header[..MAGIC.len()] != MAGIC {
            return Err("the project container magic is wrong".to_owned());
        }
        let version = read_u16(&header, OFF_VERSION);
        if version != CONTAINER_VERSION {
            return Err(format!(
                "unsupported encrypted project version {version}; this build reads {CONTAINER_VERSION}"
            ));
        }
        if read_u16(&header, OFF_FLAGS) != 0
            || read_u16(&header, OFF_WRAP_KIND) != WRAP_DEVICE_KEY
            || read_u16(&header, OFF_RESERVED) != 0
        {
            return Err("the project header uses an unsupported option".to_owned());
        }
        let wrap_nonce: [u8; 24] = header[OFF_WRAP_NONCE..OFF_WRAP_NONCE + 24]
            .try_into()
            .map_err(|_| "the project header is malformed".to_owned())?;
        let prefix: [u8; 16] = header[OFF_PREFIX..OFF_PREFIX + 16]
            .try_into()
            .map_err(|_| "the project header is malformed".to_owned())?;
        let wrap_aad = wrap_aad_parts(version, WRAP_DEVICE_KEY, &wrap_nonce, &prefix);
        let matrix_key = cipher_for(device_key)?;
        let wrapped = &header[OFF_WRAPPED_KEY..OFF_WRAPPED_KEY + 32 + TAG];
        let file_key = matrix_key
            .decrypt(
                &xnonce(&wrap_nonce)?,
                Payload {
                    msg: wrapped,
                    aad: &wrap_aad,
                },
            )
            .map_err(|_| {
                "cannot unlock the project: the file is damaged or belongs to another Etcharion installation"
                    .to_owned()
            })?;
        let file_key: [u8; 32] = file_key
            .try_into()
            .map_err(|_| "the project key has an unexpected length".to_owned())?;

        let file_len = inner
            .seek(SeekFrom::End(0))
            .map_err(|error| format!("cannot read the project size: {error}"))?;
        if file_len < HEADER_LEN as u64 + TERMINAL_FRAME {
            return Err("the project file is truncated".to_owned());
        }
        inner
            .seek(SeekFrom::Start(file_len - TERMINAL_FRAME))
            .map_err(|error| format!("cannot seek in the project file: {error}"))?;
        let mut terminal = [0u8; TERMINAL_FRAME as usize];
        inner
            .read_exact(&mut terminal)
            .map_err(|_| "the project trailer is missing".to_owned())?;
        if u32::from_le_bytes([terminal[0], terminal[1], terminal[2], terminal[3]]) != 8 {
            return Err("the project trailer is malformed".to_owned());
        }
        let cipher = cipher_for(&file_key)?;
        let total = decrypt_frame(&cipher, &header, &prefix, TERMINAL_INDEX, &terminal[4..])
            .map_err(|_| "the project file is damaged or truncated".to_owned())?;
        let total_len = u64::from_le_bytes(
            total
                .as_slice()
                .try_into()
                .map_err(|_| "the project trailer is malformed".to_owned())?,
        );
        let expected = expected_file_len(total_len)?;
        if expected != file_len {
            return Err("the project file is truncated or has trailing bytes".to_owned());
        }
        Ok(Self {
            inner,
            cipher,
            header,
            prefix,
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
        let offset = (HEADER_LEN as u64)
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

fn wrap_aad_parts(
    version: u16,
    wrap_kind: u16,
    wrap_nonce: &[u8; 24],
    prefix: &[u8; 16],
) -> [u8; WRAP_AAD_LEN] {
    let mut aad = [0u8; WRAP_AAD_LEN];
    aad[..MAGIC.len()].copy_from_slice(&MAGIC);
    aad[OFF_VERSION..OFF_VERSION + 2].copy_from_slice(&version.to_le_bytes());
    aad[OFF_FLAGS..OFF_FLAGS + 2].copy_from_slice(&0u16.to_le_bytes());
    aad[OFF_WRAP_KIND..OFF_WRAP_KIND + 2].copy_from_slice(&wrap_kind.to_le_bytes());
    aad[OFF_RESERVED..OFF_RESERVED + 2].copy_from_slice(&0u16.to_le_bytes());
    aad[OFF_WRAP_NONCE..OFF_WRAP_NONCE + 24].copy_from_slice(wrap_nonce);
    aad[40..56].copy_from_slice(prefix);
    aad
}

fn frame_nonce(prefix: &[u8; 16], index: u64) -> [u8; 24] {
    let mut nonce = [0u8; 24];
    nonce[..16].copy_from_slice(prefix);
    nonce[16..].copy_from_slice(&index.to_be_bytes());
    nonce
}

fn frame_aad(header: &Header, index: u64, len: usize) -> Vec<u8> {
    let mut aad = Vec::with_capacity(HEADER_LEN + 12);
    aad.extend_from_slice(header);
    aad.extend_from_slice(&index.to_be_bytes());
    aad.extend_from_slice(&(len as u32).to_be_bytes());
    aad
}

fn encrypt_frame(
    cipher: &XChaCha20Poly1305,
    header: &Header,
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
    header: &Header,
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

fn expected_file_len(total_len: u64) -> Result<u64, String> {
    let full = total_len / CHUNK as u64;
    let rest = total_len % CHUNK as u64;
    let mut expected = HEADER_LEN as u64;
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

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const KEY_A: DeviceKey = [0x11; 32];
    const KEY_B: DeviceKey = [0x22; 32];

    fn encrypted(payload: &[u8], key: &DeviceKey) -> Vec<u8> {
        let mut out = Vec::new();
        let mut writer = EncryptedWriter::new(&mut out, key).expect("header");
        writer.write_all(payload).expect("payload");
        writer.finish().expect("finish");
        out
    }

    fn decrypted(bytes: &[u8], key: &DeviceKey) -> Result<Vec<u8>, String> {
        let mut reader = EncryptedReader::new(Cursor::new(bytes), key)?;
        let mut out = Vec::new();
        reader
            .read_to_end(&mut out)
            .map_err(|error| error.to_string())?;
        Ok(out)
    }

    #[test]
    fn payloads_around_the_chunk_bounds_round_trip() {
        for len in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 3 * CHUNK + 17] {
            let payload = (0..len)
                .map(|index| (index % 251) as u8)
                .collect::<Vec<_>>();
            let bytes = encrypted(&payload, &KEY_A);
            assert_eq!(decrypted(&bytes, &KEY_A).unwrap(), payload, "len {len}");
        }
    }

    #[test]
    fn seeking_reads_the_same_bytes_as_a_linear_pass() {
        let payload = (0..(2 * CHUNK + 333))
            .map(|index| (index % 251) as u8)
            .collect::<Vec<_>>();
        let bytes = encrypted(&payload, &KEY_A);
        let mut reader = EncryptedReader::new(Cursor::new(bytes), &KEY_A).unwrap();
        assert_eq!(reader.seek(SeekFrom::End(0)).unwrap(), payload.len() as u64);
        assert_eq!(
            reader.seek(SeekFrom::Start(CHUNK as u64 + 100)).unwrap(),
            CHUNK as u64 + 100
        );
        let mut slice = [0u8; 50];
        reader.read_exact(&mut slice).unwrap();
        assert_eq!(&slice[..], &payload[CHUNK + 100..CHUNK + 150]);
        assert_eq!(
            reader.seek(SeekFrom::Current(-10)).unwrap(),
            CHUNK as u64 + 140
        );
        let mut byte = [0u8; 1];
        reader.read_exact(&mut byte).unwrap();
        assert_eq!(byte[0], payload[CHUNK + 140]);
        assert!(
            reader
                .seek(SeekFrom::Start(payload.len() as u64 + 1))
                .is_err()
        );
    }

    #[test]
    fn a_wrong_key_is_refused() {
        let bytes = encrypted(b"secret board", &KEY_A);
        assert!(decrypted(&bytes, &KEY_B).is_err());
    }

    #[test]
    fn tampered_header_body_and_truncation_are_refused() {
        let payload = vec![7u8; CHUNK + 40];
        let bytes = encrypted(&payload, &KEY_A);
        let mut bad = bytes.clone();
        bad[OFF_PREFIX] ^= 1;
        assert!(decrypted(&bad, &KEY_A).is_err(), "prefix tamper");
        let mut bad = bytes.clone();
        bad[OFF_WRAPPED_KEY] ^= 1;
        assert!(decrypted(&bad, &KEY_A).is_err(), "wrapped key tamper");
        let mut bad = bytes.clone();
        bad[HEADER_LEN + 10] ^= 1;
        assert!(decrypted(&bad, &KEY_A).is_err(), "body tamper");
        assert!(
            decrypted(&bytes[..bytes.len() - 1], &KEY_A).is_err(),
            "truncated"
        );
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(decrypted(&extra, &KEY_A).is_err(), "trailing byte");
    }

    #[test]
    fn no_plaintext_survives_in_the_container() {
        let marker = b"SECRET-BOARD-NAME";
        let bytes = encrypted(marker, &KEY_A);
        assert!(!bytes.windows(marker.len()).any(|window| window == marker));
        assert!(is_container(&bytes));
    }
}
