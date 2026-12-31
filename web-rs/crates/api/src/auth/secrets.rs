//! What Better Auth keeps in the tables so that a copy of them opens nothing: passwords (scrypt), and columns encrypted
//! with a key made of `BETTER_AUTH_SECRET`. The forms are Better Auth's to the byte, since Node reads what Rust wrote
//! and Rust what Node wrote.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use crate::fail::Fail;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}

/// `scrypt(password.normalize('NFKC'), salt, 64, { N: 16384, r: 16, p: 1 })`, in hex. The salt is the hex text itself.
fn derive(password: &str, salt: &str) -> Result<String, Fail> {
    let password: String = password.nfkc().collect();
    let params = scrypt::Params::new(14, 16, 1).map_err(Fail::broke)?;
    let mut key = [0u8; 64];
    scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut key).map_err(Fail::broke)?;
    Ok(hex(&key))
}

/// Each derivation holds 32 MB and a thread for a while: so many at once and no more, and never on the thread that
/// answers requests.
static DERIVING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Fail> + Send + 'static,
) -> Result<T, Fail> {
    let _turn = DERIVING.acquire().await.map_err(Fail::broke)?;
    tokio::task::spawn_blocking(work).await.map_err(Fail::broke)?
}

/// `hashPassword`: `<32 hex of salt>:<128 hex of key>`.
pub async fn hash_password(password: &str) -> Result<String, Fail> {
    let password = password.to_owned();
    off_the_runtime(move || {
        let salt = hex(&crate::id::random::<16>());
        let key = derive(&password, &salt)?;
        Ok(format!("{salt}:{key}"))
    })
    .await
}

/// `verifyPassword`. A hash that is none is an error, as in Node.
pub async fn verify_password(hash: &str, password: &str) -> Result<bool, Fail> {
    let mut parts = hash.split(':');
    let (Some(salt), Some(key)) = (parts.next().filter(|s| !s.is_empty()), parts.next().filter(|k| !k.is_empty()))
    else {
        return Err(Fail::broke("Invalid password hash"));
    };
    let (salt, key, password) = (salt.to_owned(), key.to_owned(), password.to_owned());
    off_the_runtime(move || Ok(same(derive(&password, &salt)?.as_bytes(), key.as_bytes()))).await
}

/// Equal, in a time that does not tell how much of them is.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && std::hint::black_box(a.iter().zip(b).fold(0u8, |all, (a, b)| all | (a ^ b))) == 0
}

fn cipher(secret: &str) -> Result<XChaCha20Poly1305, Fail> {
    let key = Sha256::digest(secret.as_bytes());
    XChaCha20Poly1305::new_from_slice(&key).map_err(Fail::broke)
}

/// `symmetricEncrypt`: hex of a 24-byte nonce, the text under XChaCha20-Poly1305 and its tag.
pub fn encrypt(secret: &str, text: &str) -> Result<String, Fail> {
    let nonce = crate::id::random::<24>();
    let sealed =
        cipher(secret)?.encrypt(&XNonce::from(nonce), text.as_bytes()).map_err(|_| Fail::broke("could not encrypt"))?;
    Ok(hex(&[nonce.as_slice(), &sealed].concat()))
}

/// `symmetricDecrypt`.
pub fn decrypt(secret: &str, sealed: &str) -> Result<String, Fail> {
    let broke = || Fail::broke("could not decrypt");
    let bytes = from_hex(sealed).filter(|bytes| bytes.len() >= 40).ok_or_else(broke)?;
    let (nonce, sealed) = bytes.split_at(24);
    let nonce: [u8; 24] = nonce.try_into().map_err(|_| broke())?;
    let text = cipher(secret)?.decrypt(&XNonce::from(nonce), sealed).map_err(|_| broke())?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_password_is_checked_as_better_auth_hashed_it() {
        let hash = hash_password("correct horse 9").await.unwrap();
        assert!(verify_password(&hash, "correct horse 9").await.unwrap());
        assert!(!verify_password(&hash, "correct horse 8").await.unwrap());
        assert!(verify_password("nothing", "x").await.is_err());
    }

    #[test]
    fn what_is_sealed_opens_with_its_secret_alone() {
        let sealed = encrypt("secret", "token É").unwrap();
        assert_eq!(decrypt("secret", &sealed).unwrap(), "token É");
        assert!(decrypt("other", &sealed).is_err());
        assert!(decrypt("secret", "abc").is_err());
    }
}
