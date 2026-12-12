use crate::DocumentError;
use lopdf::{
    Document, EncryptionState, EncryptionVersion, Object, Permissions,
    encryption::crypt_filters::{Aes256CryptFilter, CryptFilter},
};
use std::{collections::BTreeMap, io::Write, sync::Arc};
use zeroize::Zeroizing;

const FILTER: &[u8] = b"StdCF";
const FILE_KEY_LEN: usize = 32;
const IDENTIFIER_LEN: usize = 16;
use super::defaults::{MAX_PASSWORD_BYTES, MAX_PASSWORD_INPUT};

pub(super) fn valid(password: &str) -> bool {
    if password.len() > MAX_PASSWORD_INPUT || password.chars().any(char::is_control) {
        return false;
    }
    // Reject empty mapped passwords and avoid the encoder's silent truncation.
    let Ok(value) = stringprep::saslprep(password) else {
        return false;
    };
    let prepared = Zeroizing::new(value.into_owned());
    !prepared.trim().is_empty() && prepared.len() <= MAX_PASSWORD_BYTES
}

/// Encrypts the generated document before any bytes reach the output file.
pub(super) fn write(
    bytes: &[u8],
    password: &str,
    writer: &mut impl Write,
) -> Result<(), DocumentError> {
    let mut document = Document::load_mem(bytes)?;
    let mut key = Zeroizing::new([0_u8; FILE_KEY_LEN]);
    let mut identifier = [0_u8; IDENTIFIER_LEN];
    getrandom::fill(key.as_mut())?;
    getrandom::fill(&mut identifier)?;
    let id = Object::String(identifier.to_vec(), lopdf::StringFormat::Hexadecimal);
    document
        .trailer
        .set(b"ID", Object::Array(vec![id.clone(), id]));
    document.version = "2.0".to_owned();
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(FILTER.to_vec(), filter)]),
        file_encryption_key: key.as_ref(),
        stream_filter: FILTER.to_vec(),
        string_filter: FILTER.to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    })?;
    document.encrypt(&state)?;
    document.save_to(writer).map_err(DocumentError::Write)?;
    Ok(())
}
