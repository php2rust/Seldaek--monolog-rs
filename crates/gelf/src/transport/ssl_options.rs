//! `Gelf\Transport\SslOptions`: the SSL options of a TCP or HTTP
//! transport, as a PHP stream context.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/SslOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `SslOptions`: the SSL options of a TCP or HTTP transport, as a PHP stream
/// context.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "the PHP class's three flags")]
pub struct SslOptions {
    verify_peer: bool,
    allow_self_signed: bool,
    verify_peer_name: bool,
    ca_file: Option<String>,
    ciphers: Option<String>,
}

impl Default for SslOptions {
    fn default() -> Self {
        Self {
            verify_peer: true,
            allow_self_signed: false,
            verify_peer_name: true,
            ca_file: None,
            ciphers: None,
        }
    }
}

impl SslOptions {
    /// `getAllowSelfSigned()`: `false` by default.
    pub const fn get_allow_self_signed(&self) -> bool {
        self.allow_self_signed
    }

    /// `setAllowSelfSigned($allowSelfSigned)`.
    pub const fn set_allow_self_signed(&mut self, allow_self_signed: bool) {
        self.allow_self_signed = allow_self_signed;
    }

    /// `getCaFile()`: the file of the certificate authorities; `None` for the
    /// built-in ones.
    pub fn get_ca_file(&self) -> Option<&str> {
        self.ca_file.as_deref()
    }

    /// `setCaFile($caFile)`.
    pub fn set_ca_file(&mut self, ca_file: Option<&str>) {
        self.ca_file = ca_file.map(str::to_owned);
    }

    /// `getCiphers()`.
    pub fn get_ciphers(&self) -> Option<&str> {
        self.ciphers.as_deref()
    }

    /// `setCiphers($ciphers)`: an OpenSSL cipher list, which the
    /// rustls connection does not read.
    pub fn set_ciphers(&mut self, ciphers: Option<&str>) {
        self.ciphers = ciphers.map(str::to_owned);
    }

    /// `getVerifyPeer()`: whether the certificate of the server is checked;
    /// `true` by default.
    pub const fn get_verify_peer(&self) -> bool {
        self.verify_peer
    }

    /// `setVerifyPeer($verifyPeer)`.
    pub const fn set_verify_peer(&mut self, verify_peer: bool) {
        self.verify_peer = verify_peer;
    }

    /// `getVerifyPeerName()`: whether the certificate must have the name of the
    /// server; `true` by default.
    pub const fn get_verify_peer_name(&self) -> bool {
        self.verify_peer_name
    }

    /// `setVerifyPeerName($verifyPeerName)`.
    pub const fn set_verify_peer_name(&mut self, verify_peer_name: bool) {
        self.verify_peer_name = verify_peer_name;
    }

    /// `toStreamContext($serverName)`: `['ssl' => [...]]`.
    pub fn to_stream_context(&self, server_name: Option<&str>) -> PhpArray {
        let mut ssl_context = PhpArray::new();
        ssl_context.insert("verify_peer", self.verify_peer.into());
        ssl_context.insert("verify_peer_name", self.verify_peer_name.into());
        ssl_context.insert("allow_self_signed", self.allow_self_signed.into());
        if let Some(ca_file) = &self.ca_file {
            ssl_context.insert("cafile", ca_file.as_str().into());
        }
        if let Some(ciphers) = &self.ciphers {
            ssl_context.insert("ciphers", ciphers.as_str().into());
        }
        if let Some(server_name) = server_name {
            ssl_context.insert("SNI_enabled", true.into());
            ssl_context.insert("peer_name", server_name.into());
            if self.verify_peer {
                ssl_context.insert("peer_name", server_name.into());
            }
        }
        let mut context = PhpArray::new();
        context.insert("ssl", Value::Array(ssl_context));
        context
    }
}
