use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce
};
use argon2::{
    password_hash::rand_core::RngCore,
    Argon2, Params
};
use rand::Rng;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};

pub struct CryptoManager {
    key: Key<Aes256Gcm>,
}

impl CryptoManager {
    pub fn new(password: &str, salt: &[u8]) -> Self {
        let key = Self::derive_key(password, salt);
        Self { key }
    }

    fn derive_key(password: &str, salt: &[u8]) -> Key<Aes256Gcm> {
        let mut key_buffer = [0u8; 32];
        let params = Params::new(Argon2::default().params().m_cost(), 3, 1, None).unwrap();
        let argon2 = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
        
        argon2.hash_password_into(password.as_bytes(), salt, &mut key_buffer).unwrap();
        
        let key = *Key::<Aes256Gcm>::from_slice(&key_buffer);
        key
    }

    pub fn generate_salt() -> [u8; 16] {
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        salt
    }

    pub fn encrypt(&self, data: &str) -> Result<String, String> {
        let cipher = Aes256Gcm::new(&self.key);
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng); // 96-bits; unique per message
        let ciphertext = cipher.encrypt(&nonce, data.as_bytes())
            .map_err(|e| format!("Encryption failure: {}", e))?;
        
        // Combine nonce and ciphertext, then base64 encode
        let mut combined = nonce.to_vec();
        combined.extend(ciphertext);
        
        Ok(BASE64.encode(combined))
    }

    pub fn decrypt(&self, encrypted_data: &str) -> Result<String, String> {
        let decoded = BASE64.decode(encrypted_data)
            .map_err(|e| format!("Base64 decode failure: {}", e))?;
        
        if decoded.len() < 12 {
            return Err("Invalid data length".to_string());
        }

        let (nonce_bytes, ciphertext) = decoded.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);
        let cipher = Aes256Gcm::new(&self.key);

        let plaintext = cipher.decrypt(nonce, ciphertext)
            .map_err(|e| format!("Decryption failure: {}", e))?;

        String::from_utf8(plaintext).map_err(|e| format!("UTF-8 parse error: {}", e))
    }
}

pub fn generate_password(length: usize, include_symbols: bool) -> String {
    let mut rng = rand::thread_rng();
    let charset = if include_symbols {
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!@#$%^&*()_+-=[]{}|;:,.<>?"
    } else {
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
    };

    (0..length)
        .map(|_| {
            let idx = rng.gen_range(0..charset.len());
            charset.chars().nth(idx).unwrap()
        })
        .collect()
}

pub fn generate_secret_key(length: usize) -> String {
    // Generate a hex string or base64 string of random bytes
    let mut bytes = vec![0u8; length];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

