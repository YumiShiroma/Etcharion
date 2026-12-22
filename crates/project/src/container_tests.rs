use super::*;
use std::io::Cursor;

const KEY_A: DeviceKey = [0x11; 32];
const KEY_B: DeviceKey = [0x22; 32];
const PASSWORD: &str = "correct horse battery staple";

fn encrypted(payload: &[u8], key: &DeviceKey) -> Vec<u8> {
    let mut out = Vec::new();
    let mut writer = EncryptedWriter::new(
        &mut out,
        Protection {
            device_key: Some(key),
            password: None,
            recovery: None,
        },
    )
    .expect("header");
    writer.write_all(payload).expect("payload");
    writer.finish().expect("finish");
    out
}

fn shared(payload: &[u8], key: &DeviceKey, password: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut writer = EncryptedWriter::new(
        &mut out,
        Protection {
            device_key: Some(key),
            password: Some(password),
            recovery: None,
        },
    )
    .expect("header");
    writer.write_all(payload).expect("payload");
    writer.finish().expect("finish");
    out
}

fn recovery_encrypted(payload: &[u8], key: &DeviceKey, recovery: &RecoveryKey) -> Vec<u8> {
    let mut out = Vec::new();
    let mut writer = EncryptedWriter::new(
        &mut out,
        Protection {
            device_key: Some(key),
            password: None,
            recovery: Some(recovery),
        },
    )
    .expect("header");
    writer.write_all(payload).expect("payload");
    writer.finish().expect("finish");
    out
}

fn decrypted(bytes: &[u8], key: &DeviceKey) -> Result<Vec<u8>, UnlockError> {
    let mut reader = EncryptedReader::new(Cursor::new(bytes), Some(key), None)?;
    let mut out = Vec::new();
    reader
        .read_to_end(&mut out)
        .map_err(|error| UnlockError::Damaged(error.to_string()))?;
    Ok(out)
}

fn decrypted_with_password(bytes: &[u8], password: &str) -> Result<Vec<u8>, UnlockError> {
    let mut reader = EncryptedReader::new(Cursor::new(bytes), None, Some(password))?;
    let mut out = Vec::new();
    reader
        .read_to_end(&mut out)
        .map_err(|error| UnlockError::Damaged(error.to_string()))?;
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
    let mut reader = EncryptedReader::new(Cursor::new(bytes), Some(&KEY_A), None).unwrap();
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
fn a_shared_copy_opens_with_its_password_or_the_device_key() {
    let payload = b"shared board geometry";
    let bytes = shared(payload, &KEY_A, PASSWORD);
    assert_eq!(decrypted(&bytes, &KEY_A).unwrap(), payload);
    assert_eq!(decrypted_with_password(&bytes, PASSWORD).unwrap(), payload);
    assert_eq!(
        EncryptedReader::new(Cursor::new(&bytes), None, None).err(),
        Some(UnlockError::PasswordRequired)
    );
    assert_eq!(
        EncryptedReader::new(Cursor::new(&bytes), Some(&KEY_B), None).err(),
        Some(UnlockError::PasswordRequired)
    );
    assert_eq!(
        EncryptedReader::new(Cursor::new(&bytes), None, Some("wrong password")).err(),
        Some(UnlockError::WrongPassword)
    );
    assert!(
        !bytes
            .windows(PASSWORD.len())
            .any(|window| window == PASSWORD.as_bytes())
    );
}

#[test]
fn tampered_header_body_and_truncation_are_refused() {
    let payload = vec![7u8; CHUNK + 40];
    let bytes = encrypted(&payload, &KEY_A);
    // v2 device-only header: 16-byte prefix, 74-byte slot, 16-byte prefix.
    let body = V2_PREFIX_LEN + DEVICE_SLOT_LEN + 16;
    let mut bad = bytes.clone();
    bad[body - 16] ^= 1;
    assert!(decrypted(&bad, &KEY_A).is_err(), "prefix tamper");
    let mut bad = bytes.clone();
    bad[V2_PREFIX_LEN + 2 + 24] ^= 1;
    assert!(decrypted(&bad, &KEY_A).is_err(), "wrapped key tamper");
    let mut bad = bytes.clone();
    bad[body + 10] ^= 1;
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
fn a_version_one_container_still_opens() {
    let payload = b"old container payload";
    let key = &KEY_A;
    let file_key = [0x33u8; 32];
    let wrap_nonce = [0x44u8; 24];
    let prefix = [0x55u8; 16];
    let aad = slot_wrap_aad(
        CONTAINER_VERSION_V1,
        WRAP_DEVICE_KEY,
        &wrap_nonce,
        None,
        &prefix,
    );
    let wrapped = cipher_for(key)
        .unwrap()
        .encrypt(
            &xnonce(&wrap_nonce).unwrap(),
            Payload {
                msg: &file_key,
                aad: &aad,
            },
        )
        .unwrap();
    let mut header = Vec::new();
    header.extend_from_slice(&MAGIC);
    header.extend_from_slice(&CONTAINER_VERSION_V1.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&WRAP_DEVICE_KEY.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&wrap_nonce);
    header.extend_from_slice(&wrapped);
    header.extend_from_slice(&prefix);
    let cipher = cipher_for(&file_key).unwrap();
    let frame = encrypt_frame(&cipher, &header, &prefix, 0, payload).unwrap();
    let total = (payload.len() as u64).to_le_bytes();
    let terminal = encrypt_frame(&cipher, &header, &prefix, TERMINAL_INDEX, &total).unwrap();
    let mut bytes = header;
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&frame);
    bytes.extend_from_slice(&8u32.to_le_bytes());
    bytes.extend_from_slice(&terminal);
    assert_eq!(decrypted(&bytes, &KEY_A).unwrap(), payload);
    assert!(decrypted(&bytes, &KEY_B).is_err());
}

#[test]
fn no_plaintext_survives_in_the_container() {
    let marker = b"SECRET-BOARD-NAME";
    let bytes = encrypted(marker, &KEY_A);
    assert!(!bytes.windows(marker.len()).any(|window| window == marker));
    assert!(is_container(&bytes));
    let shared = shared(marker, &KEY_A, PASSWORD);
    assert!(!shared.windows(marker.len()).any(|window| window == marker));
}

#[test]
fn hostile_kdf_parameters_are_refused() {
    let bad = KdfParams {
        salt: [0u8; 16],
        m_cost: u32::MAX,
        t_cost: 1,
        p_cost: 1,
    };
    assert!(bad.validate().is_err());
    let weak = KdfParams {
        salt: [0u8; 16],
        m_cost: 16,
        t_cost: 1,
        p_cost: 1,
    };
    assert!(weak.validate().is_err());
    let fine = KdfParams {
        salt: [0u8; 16],
        m_cost: KDF_MEMORY_MIN_KIB,
        t_cost: 1,
        p_cost: 1,
    };
    assert!(fine.validate().is_ok());
}

#[test]
fn a_recovery_slot_opens_with_the_device_key_or_its_password() {
    let payload = b"recovery board geometry";
    let recovery = RecoveryKey::from_password(PASSWORD).expect("derive recovery key");
    let bytes = recovery_encrypted(payload, &KEY_A, &recovery);
    assert_eq!(decrypted(&bytes, &KEY_A).unwrap(), payload);
    assert_eq!(decrypted_with_password(&bytes, PASSWORD).unwrap(), payload);
    assert_eq!(
        EncryptedReader::new(Cursor::new(&bytes), Some(&KEY_B), None).err(),
        Some(UnlockError::PasswordRequired)
    );
    assert_eq!(
        EncryptedReader::new(Cursor::new(&bytes), Some(&KEY_B), Some("wrong password")).err(),
        Some(UnlockError::WrongPassword)
    );
    let stored = recovery.to_bytes();
    assert_eq!(
        RecoveryKey::from_bytes(&stored).unwrap().to_bytes(),
        stored,
        "recovery key sidecar round trip"
    );
    let mut bad = stored;
    bad[0] ^= 0xff;
    assert!(RecoveryKey::from_bytes(&bad).is_err());
    assert!(RecoveryKey::from_bytes(&stored[..70 - 1]).is_err());
}
