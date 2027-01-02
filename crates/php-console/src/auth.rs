//! `PhpConsole\Auth`: PHP Console client authorization by password.
//!
//! PHP reads `$_SERVER` when it computes the public key; here the client
//! id is read from the [`Environment`] when the object is built.
//!
//! Upstream: php-console/php-console src/PhpConsole/Auth.php

use std::fmt::Write as _;

use sha2::{Digest as _, Sha256};

use crate::connector::{ClientAuth, ServerAuthStatus};
use crate::environment::Environment;

/// `Auth::PASSWORD_HASH_SALT`.
pub const PASSWORD_HASH_SALT: &str = "NeverChangeIt:)";

/// `Auth`: PHP Console client authorization by password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Auth {
    password_hash: String,
    client_uid: String,
}

impl Auth {
    /// `new Auth($password, $publicKeyByIp)`: with `public_key_by_ip`, the
    /// key depends on `REMOTE_ADDR` and `HTTP_X_FORWARDED_FOR`.
    pub fn new(password: &[u8], public_key_by_ip: bool, environment: &dyn Environment) -> Self {
        let mut salted = password.to_vec();
        salted.extend_from_slice(PASSWORD_HASH_SALT.as_bytes());
        let mut client_uid = String::new();
        if public_key_by_ip {
            for name in ["REMOTE_ADDR", "HTTP_X_FORWARDED_FOR"] {
                if let Some(value) = environment.server(name) {
                    client_uid.push_str(&value.to_string_lossy());
                }
            }
        }
        Self {
            password_hash: hash(&salted),
            client_uid,
        }
    }

    /// `getServerAuthStatus($clientAuth)`.
    pub fn get_server_auth_status(&self, client_auth: Option<&ClientAuth>) -> ServerAuthStatus {
        ServerAuthStatus {
            public_key: self.get_public_key(),
            is_success: client_auth.is_some_and(|client_auth| self.is_valid_auth(client_auth)),
        }
    }

    /// `isValidAuth($clientAuth)`.
    pub fn is_valid_auth(&self, client_auth: &ClientAuth) -> bool {
        client_auth.public_key.as_deref() == Some(self.get_public_key().as_str())
            && client_auth.token.as_deref() == Some(self.get_token().as_str())
    }

    /// `getPublicKey()`.
    pub fn get_public_key(&self) -> String {
        hash(format!("{}{}", self.client_uid, self.password_hash).as_bytes())
    }

    /// `getSignature($string)`.
    pub fn get_signature(&self, string: &[u8]) -> String {
        let mut data = format!("{}{}", self.password_hash, self.get_public_key()).into_bytes();
        data.extend_from_slice(string);
        hash(&data)
    }

    /// `getToken()`.
    fn get_token(&self) -> String {
        hash(format!("{}{}", self.password_hash, self.get_public_key()).as_bytes())
    }
}

/// `hash('sha256', $string)`.
fn hash(string: &[u8]) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(string) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}
