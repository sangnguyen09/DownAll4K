use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use once_cell::sync::Lazy;
use rand::RngCore;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex as StdMutex, Weak},
};
use tokio::sync::{Mutex, OwnedMutexGuard};

const COOKIE_MAGIC: &[u8] = b"DA4KCOOKIE1";
const NONCE_LENGTH: usize = 12;
const KEYRING_SERVICE: &str = "com.ntsgenai.downall4k";
const KEYRING_COOKIE_KEY: &str = "browser_cookie_encryption_key_v1";
static COOKIE_LOCKS: Lazy<StdMutex<HashMap<PathBuf, Weak<Mutex<()>>>>> =
    Lazy::new(|| StdMutex::new(HashMap::new()));

#[derive(Clone, Debug)]
pub struct CookieStorePaths {
    pub plaintext: PathBuf,
    pub encrypted: PathBuf,
}

impl CookieStorePaths {
    pub fn has_cookies(&self) -> bool {
        self.plaintext.is_file() || self.encrypted.is_file()
    }
}

pub struct CookieLease {
    paths: CookieStorePaths,
    _guard: OwnedMutexGuard<()>,
}

pub struct CookieSnapshot {
    path: PathBuf,
}

impl CookieLease {
    pub async fn open(paths: CookieStorePaths) -> Result<Self, String> {
        let lock = cookie_lock(&paths.encrypted)?;
        let guard = lock.lock_owned().await;
        if !paths.plaintext.is_file() && paths.encrypted.is_file() {
            decrypt_cookie_file(&paths)?;
        }
        Ok(Self {
            paths,
            _guard: guard,
        })
    }

    pub fn plaintext_path(&self) -> &PathBuf {
        &self.paths.plaintext
    }

    pub fn snapshot(&self) -> Result<CookieSnapshot, String> {
        let parent = self
            .paths
            .plaintext
            .parent()
            .ok_or("Cookie store has no parent directory")?;
        let path = parent.join(format!(
            ".browser-cookies-{}.txt",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::copy(&self.paths.plaintext, &path)
            .map_err(|error| format!("Cannot create temporary cookie snapshot: {error}"))?;
        Ok(CookieSnapshot { path })
    }
}

impl CookieSnapshot {
    pub fn path(&self) -> &PathBuf {
        &self.path
    }
}

impl Drop for CookieSnapshot {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                eprintln!(
                    "[Security] cannot remove temporary cookie snapshot: {}",
                    crate::public_error::redact_diagnostic(&error.to_string())
                );
            }
        }
    }
}

fn cookie_lock(path: &PathBuf) -> Result<Arc<Mutex<()>>, String> {
    let mut locks = COOKIE_LOCKS
        .lock()
        .map_err(|_| "Cookie lock registry is unavailable".to_string())?;
    if let Some(lock) = locks.get(path).and_then(Weak::upgrade) {
        return Ok(lock);
    }
    let lock = Arc::new(Mutex::new(()));
    locks.insert(path.clone(), Arc::downgrade(&lock));
    Ok(lock)
}

impl Drop for CookieLease {
    fn drop(&mut self) {
        if !self.paths.plaintext.is_file() {
            return;
        }
        match encrypt_cookie_file(&self.paths) {
            Ok(()) => {
                if let Err(error) = std::fs::remove_file(&self.paths.plaintext) {
                    eprintln!(
                        "[Security] cannot remove plaintext cookie store: {}",
                        crate::public_error::redact_diagnostic(&error.to_string())
                    );
                }
            }
            Err(error) => {
                eprintln!(
                    "[Security] cannot encrypt cookie store; plaintext retained: {}",
                    crate::public_error::redact_diagnostic(&error)
                );
            }
        }
    }
}

/// The key stays in the operating system's credential store and is created on first use.
fn cookie_key() -> Result<[u8; 32], String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_COOKIE_KEY)
        .map_err(|error| format!("Cannot open the credential store: {error}"))?;
    match entry.get_password() {
        Ok(encoded) => STANDARD
            .decode(encoded)
            .map_err(|error| format!("Invalid cookie encryption key: {error}"))?
            .try_into()
            .map_err(|_| "Invalid cookie encryption key length".to_string()),
        Err(keyring::Error::NoEntry) => {
            let mut key = [0_u8; 32];
            rand::thread_rng().fill_bytes(&mut key);
            entry
                .set_password(&STANDARD.encode(key))
                .map_err(|error| format!("Cannot save the cookie encryption key: {error}"))?;
            Ok(key)
        }
        Err(error) => Err(format!("Cannot read the cookie encryption key: {error}")),
    }
}

fn encrypt_cookie_file(paths: &CookieStorePaths) -> Result<(), String> {
    let plaintext = std::fs::read(&paths.plaintext)
        .map_err(|error| format!("Cannot read cookie store: {error}"))?;
    let key = cookie_key()?;
    let output = encrypt_cookie_bytes(&key, &plaintext)?;
    write_atomic(&paths.encrypted, &output)
}

fn encrypt_cookie_bytes(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|error| format!("Cannot initialize cookie cipher: {error}"))?;
    let mut nonce = [0_u8; NONCE_LENGTH];
    rand::thread_rng().fill_bytes(&mut nonce);
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), plaintext.as_ref())
        .map_err(|error| format!("Cannot encrypt cookie store: {error}"))?;
    let mut output = Vec::with_capacity(COOKIE_MAGIC.len() + NONCE_LENGTH + ciphertext.len());
    output.extend_from_slice(COOKIE_MAGIC);
    output.extend_from_slice(&nonce);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

fn decrypt_cookie_file(paths: &CookieStorePaths) -> Result<(), String> {
    let encrypted = std::fs::read(&paths.encrypted)
        .map_err(|error| format!("Cannot read encrypted cookie store: {error}"))?;
    if encrypted.len() <= COOKIE_MAGIC.len() + NONCE_LENGTH || !encrypted.starts_with(COOKIE_MAGIC)
    {
        return Err("Encrypted cookie store has an invalid format".into());
    }
    let key = cookie_key()?;
    let plaintext = decrypt_cookie_bytes(&key, &encrypted)?;
    write_atomic(&paths.plaintext, &plaintext)
}

fn decrypt_cookie_bytes(key: &[u8; 32], encrypted: &[u8]) -> Result<Vec<u8>, String> {
    if encrypted.len() <= COOKIE_MAGIC.len() + NONCE_LENGTH || !encrypted.starts_with(COOKIE_MAGIC)
    {
        return Err("Encrypted cookie store has an invalid format".into());
    }
    let nonce_start = COOKIE_MAGIC.len();
    let ciphertext_start = nonce_start + NONCE_LENGTH;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|error| format!("Cannot initialize cookie cipher: {error}"))?;
    cipher
        .decrypt(
            Nonce::from_slice(&encrypted[nonce_start..ciphertext_start]),
            &encrypted[ciphertext_start..],
        )
        .map_err(|_| "Cannot decrypt cookie store with this OS account".to_string())
}

fn write_atomic(path: &PathBuf, content: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create cookie directory: {error}"))?;
    }
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
    std::fs::write(&temporary, content)
        .map_err(|error| format!("Cannot write cookie temporary file: {error}"))?;
    if path.exists() {
        std::fs::remove_file(path)
            .map_err(|error| format!("Cannot replace encrypted cookie store: {error}"))?;
    }
    std::fs::rename(&temporary, path)
        .map_err(|error| format!("Cannot finalize encrypted cookie store: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_format_has_distinct_magic() {
        assert_eq!(COOKIE_MAGIC, b"DA4KCOOKIE1");
        assert_eq!(NONCE_LENGTH, 12);
    }

    #[test]
    fn cookie_cipher_round_trip_and_detects_tampering() {
        let key = [7_u8; 32];
        let encrypted = encrypt_cookie_bytes(&key, b"session=secret").unwrap();
        assert_ne!(encrypted, b"session=secret");
        assert_eq!(
            decrypt_cookie_bytes(&key, &encrypted).unwrap(),
            b"session=secret"
        );
        let mut tampered = encrypted;
        *tampered.last_mut().unwrap() ^= 1;
        assert!(decrypt_cookie_bytes(&key, &tampered).is_err());
    }
}
