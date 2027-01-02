//! `Gelf\Transport\StreamSocketClient`: a lazily opened `tcp://`,
//! `udp://` or `ssl://` socket.
//!
//! PHP opens it with `stream_socket_client()` and a stream context.
//! Here the standard library's sockets do the work (`socket2` for the
//! `socket.bindto` option), and rustls with Mozilla's root certificates
//! does `ssl://` and `tls://`. Of the `ssl` context options, it reads
//! `verify_peer`, `verify_peer_name`, `allow_self_signed`, `cafile` and
//! `peer_name`; OpenSSL's `ciphers` list has no rustls equivalent and is
//! not read. Transports hold the client as a [`SocketClient`], so that a
//! test can replace it, as PHPUnit's tests replace the property.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/StreamSocketClient.php

use std::io::{self, Read as _, Write as _};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs as _, UdpSocket};
#[expect(
    clippy::disallowed_types,
    reason = "rustls takes its client configuration and verifiers as Arcs"
)]
use std::sync::Arc;
use std::time::Duration;
use std::{fmt, fs};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, ops};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{WebPkiServerVerifier, verify_server_name};
use rustls::crypto::{CryptoProvider, aws_lc_rs, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::ParsedCertificate;
use rustls::{
    CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore,
    SignatureScheme, StreamOwned,
};
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use x509_parser::prelude::{ASN1Time, FromDer as _, X509Certificate};

/// The socket of a transport: what `StreamSocketClient` does.
pub trait SocketClient: fmt::Debug + Send {
    /// `write($buffer)`: all the bytes, or a `RuntimeException`.
    fn write(&mut self, buffer: &[u8]) -> Result<usize, Thrown>;

    /// `read($byteCount)`: at most `byte_count` bytes; none at the end.
    fn read(&mut self, byte_count: usize) -> Result<Vec<u8>, Thrown>;

    /// `close()`.
    fn close(&mut self);

    /// `isClosed()`.
    fn is_closed(&self) -> bool;

    /// `getConnectTimeout()`: seconds.
    fn get_connect_timeout(&self) -> i64;

    /// `setConnectTimeout($timeout)`: a `LogicException` while connected.
    fn set_connect_timeout(&mut self, timeout: i64) -> Result<(), Thrown>;

    /// `getContext()`.
    fn get_context(&self) -> PhpArray;

    /// `setContext($context)`: a `LogicException` while connected.
    fn set_context(&mut self, context: PhpArray) -> Result<(), Thrown>;
}

/// The open socket.
enum Connection {
    Tcp(TcpStream),
    Udp(UdpSocket),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Tcp(_) => "Tcp",
            Self::Udp(_) => "Udp",
            Self::Tls(_) => "Tls",
        })
    }
}

impl Connection {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        match self {
            Self::Tcp(stream) => stream.write(buffer),
            Self::Udp(socket) => socket.send(buffer),
            Self::Tls(stream) => stream.write(buffer),
        }
    }

    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Tcp(stream) => stream.read(buffer),
            Self::Udp(socket) => socket.recv(buffer),
            Self::Tls(stream) => stream.read(buffer),
        }
    }

    /// `stream_socket_get_name($socket, false)`.
    fn local_addr(&self) -> io::Result<SocketAddr> {
        match self {
            Self::Tcp(stream) => stream.local_addr(),
            Self::Udp(socket) => socket.local_addr(),
            Self::Tls(stream) => stream.sock.local_addr(),
        }
    }
}

/// `StreamSocketClient`: a lazily opened `tcp://`, `udp://` or `ssl://` socket.
#[derive(Debug)]
pub struct StreamSocketClient {
    scheme: String,
    host: String,
    port: i64,
    context: PhpArray,
    socket: Option<Connection>,
    connect_timeout: i64,
}

/// `DEFAULT_SOCKET_TIMEOUT`.
const DEFAULT_SOCKET_TIMEOUT: i64 = 30;

/// A socket error: `$errStr` and `$errNo`.
struct SocketError {
    errstr: String,
    errno: i64,
}

impl From<io::Error> for SocketError {
    fn from(error: io::Error) -> Self {
        Self {
            errno: error.raw_os_error().map_or(0, i64::from),
            errstr: error.to_string(),
        }
    }
}

/// A socket error with no errno.
fn socket_error(errstr: impl Into<String>) -> SocketError {
    SocketError {
        errstr: errstr.into(),
        errno: 0,
    }
}

/// `$context[$section][$name]`.
fn option<'a>(context: &'a PhpArray, section: &str, name: &str) -> Option<&'a Value> {
    match context.get(&Key::from(section)) {
        Some(Value::Array(options)) => options.get(&Key::from(name)),
        _ => None,
    }
}

/// A context option as text.
fn text_option(context: &PhpArray, section: &str, name: &str) -> Option<String> {
    option(context, section, name)
        .and_then(|value| ops::to_string(value).ok())
        .map(|text| String::from_utf8_lossy(text.as_bytes()).into_owned())
}

/// A context option as a boolean, with its default.
fn bool_option(context: &PhpArray, section: &str, name: &str, default: bool) -> bool {
    option(context, section, name).map_or(default, Value::is_truthy)
}

impl StreamSocketClient {
    /// `new StreamSocketClient($scheme, $host, $port, $context)`.
    pub fn new(scheme: &str, host: &str, port: i64, context: PhpArray) -> Self {
        Self {
            scheme: scheme.to_owned(),
            host: host.to_owned(),
            port,
            context,
            socket: None,
            connect_timeout: DEFAULT_SOCKET_TIMEOUT,
        }
    }

    /// `buildSocket()`.
    fn build_socket(&self) -> Result<Connection, Thrown> {
        let socket_descriptor = format!("{}://{}:{}", self.scheme, self.host, self.port);
        self.connect().map_err(|error| {
            Thrown::new(
                "RuntimeException",
                format!(
                    "Failed to create socket-client for {socket_descriptor}: {} ({})",
                    error.errstr, error.errno
                ),
                0,
            )
        })
    }

    /// `stream_socket_client()` for the scheme.
    fn connect(&self) -> Result<Connection, SocketError> {
        let scheme = self.scheme.to_ascii_lowercase();
        if !matches!(scheme.as_str(), "tcp" | "udp" | "ssl" | "tls") {
            return Err(socket_error(format!(
                "Unable to find the socket transport \"{}\" - did you forget to enable it when you configured PHP?",
                self.scheme
            )));
        }
        let port = u16::try_from(self.port).map_err(|_| socket_error("Failed to parse address"))?;
        let host = self
            .host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(&self.host);
        let addresses: Vec<SocketAddr> = (host, port).to_socket_addrs()?.collect();
        let mut last = socket_error("php_network_getaddresses: getaddrinfo failed");
        for address in addresses {
            match self.connect_to(&scheme, address) {
                Ok(connection) => return Ok(connection),
                Err(error) => last = error,
            }
        }
        Err(last)
    }

    /// Connects to one address.
    fn connect_to(&self, scheme: &str, address: SocketAddr) -> Result<Connection, SocketError> {
        let udp = scheme == "udp";
        let (kind, protocol) = if udp {
            (Type::DGRAM, Protocol::UDP)
        } else {
            (Type::STREAM, Protocol::TCP)
        };
        let socket = Socket::new(Domain::for_address(address), kind, Some(protocol))?;
        if let Some(bind_to) = text_option(&self.context, "socket", "bindto") {
            let local: SocketAddr = bind_to
                .parse()
                .map_err(|_| socket_error(format!("Failed to parse address \"{bind_to}\"")))?;
            socket.bind(&SockAddr::from(local))?;
        }
        let address = SockAddr::from(address);
        if udp {
            socket.connect(&address)?;
            return Ok(Connection::Udp(socket.into()));
        }
        match u64::try_from(self.connect_timeout) {
            Ok(seconds) if seconds > 0 => {
                socket.connect_timeout(&address, Duration::from_secs(seconds))?;
            }
            _ => socket.connect(&address)?,
        }
        let stream: TcpStream = socket.into();
        if scheme == "tcp" {
            return Ok(Connection::Tcp(stream));
        }
        Ok(Connection::Tls(Box::new(self.tls(stream)?)))
    }

    /// The TLS handshake, with the `ssl` context options.
    #[expect(
        clippy::disallowed_types,
        reason = "rustls takes its provider, roots, verifier and configuration as Arcs"
    )]
    fn tls(
        &self,
        stream: TcpStream,
    ) -> Result<StreamOwned<ClientConnection, TcpStream>, SocketError> {
        let tls_error = |error: rustls::Error| socket_error(error.to_string());
        let provider = Arc::new(aws_lc_rs::default_provider());
        let mut roots = RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        if let Some(ca_file) = text_option(&self.context, "ssl", "cafile") {
            let pem = fs::read(&ca_file)?;
            for certificate in CertificateDer::pem_slice_iter(&pem) {
                let certificate = certificate.map_err(|error| socket_error(error.to_string()))?;
                roots.add(certificate).map_err(tls_error)?;
            }
        }
        let verify_peer = bool_option(&self.context, "ssl", "verify_peer", true);
        let verifier = Verifier {
            webpki: WebPkiServerVerifier::builder_with_provider(
                Arc::new(roots),
                Arc::clone(&provider),
            )
            .build()
            .map_err(|error| socket_error(error.to_string()))?,
            provider: Arc::clone(&provider),
            verify_peer,
            allow_self_signed: bool_option(&self.context, "ssl", "allow_self_signed", false),
            verify_peer_name: bool_option(&self.context, "ssl", "verify_peer_name", true),
        };
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(tls_error)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        let peer_name =
            text_option(&self.context, "ssl", "peer_name").unwrap_or_else(|| self.host.clone());
        let name =
            ServerName::try_from(peer_name).map_err(|error| socket_error(error.to_string()))?;
        let connection = ClientConnection::new(Arc::new(config), name).map_err(tls_error)?;
        let mut stream = StreamOwned::new(connection, stream);
        while stream.conn.is_handshaking() {
            stream.conn.complete_io(&mut stream.sock)?;
        }
        Ok(stream)
    }

    /// `getSocket()`: the socket, opened on first use.
    fn get_socket(&mut self) -> Result<&mut Connection, Thrown> {
        // lazy initializing of socket-descriptor
        let socket = match self.socket.take() {
            Some(socket) => socket,
            None => self.build_socket()?,
        };
        Ok(self.socket.insert(socket))
    }

    /// `stream_socket_get_name($client->getSocket(), false)`: the local
    /// address, opening the socket if needed.
    pub fn local_name(&mut self) -> Result<String, Thrown> {
        self.get_socket()?
            .local_addr()
            .map(|address| address.to_string())
            .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))
    }

    /// `is_resource($client->getSocket())`: opens the socket.
    pub fn open(&mut self) -> Result<(), Thrown> {
        self.get_socket().map(|_| ())
    }
}

/// The certificate checks that the `ssl` context options ask for.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per `ssl` context option"
)]
struct Verifier {
    #[expect(clippy::disallowed_types, reason = "rustls's verifier type")]
    webpki: Arc<WebPkiServerVerifier>,
    #[expect(clippy::disallowed_types, reason = "rustls's provider type")]
    provider: Arc<CryptoProvider>,
    verify_peer: bool,
    /// `allow_self_signed`: with `verify_peer`, a certificate that is its
    /// own issuer needs no authority. Its dates, its own signature and
    /// (with `verify_peer_name`) its name are still checked, as OpenSSL
    /// does.
    allow_self_signed: bool,
    verify_peer_name: bool,
}

/// Whether the certificate is its own issuer, signed with its own key and
/// valid at `now`. What cannot be read counts against it.
fn is_self_signed(certificate: &CertificateDer<'_>, now: UnixTime) -> bool {
    let Ok((_, parsed)) = X509Certificate::from_der(certificate) else {
        return false;
    };
    let Some(now) = i64::try_from(now.as_secs())
        .ok()
        .and_then(|seconds| ASN1Time::from_timestamp(seconds).ok())
    else {
        return false;
    };
    parsed.subject().as_raw() == parsed.issuer().as_raw()
        && parsed.verify_signature(None).is_ok()
        && parsed.validity().is_valid_at(now)
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if !self.verify_peer {
            return Ok(ServerCertVerified::assertion());
        }
        if self.allow_self_signed && is_self_signed(end_entity, now) {
            if self.verify_peer_name {
                let certificate = ParsedCertificate::try_from(end_entity)?;
                verify_server_name(&certificate, server_name)?;
            }
            return Ok(ServerCertVerified::assertion());
        }
        match self.webpki.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        ) {
            Err(rustls::Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            )) if !self.verify_peer_name => Ok(ServerCertVerified::assertion()),
            result => result,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.webpki.supported_verify_schemes()
    }
}

/// The `LogicException` for a change while connected.
fn open_connection_error() -> Thrown {
    Thrown::new(
        "LogicException",
        "Cannot change socket properties with an open connection",
        0,
    )
}

impl SocketClient for StreamSocketClient {
    /// A failed write is a `RuntimeException` with PHP's `fwrite()`
    /// notice (`E_NOTICE`, 8).
    fn write(&mut self, buffer: &[u8]) -> Result<usize, Thrown> {
        let socket = self.get_socket()?;
        let mut written = 0;
        while written < buffer.len() {
            let rest = &buffer[written..];
            match socket.write(rest) {
                Ok(0) => {
                    return Err(Thrown::new(
                        "RuntimeException",
                        "Failed to write to socket",
                        0,
                    ));
                }
                Ok(byte_count) => written += byte_count,
                Err(error) => {
                    let errno = error.raw_os_error().unwrap_or(0);
                    let text = error.to_string();
                    let text = text.split(" (os error").next().unwrap_or(&text);
                    return Err(Thrown::new(
                        "RuntimeException",
                        format!(
                            "Failed to write to socket: fwrite(): Send of {} bytes failed with errno={errno} {text} (8)",
                            rest.len()
                        ),
                        0,
                    ));
                }
            }
        }
        Ok(written)
    }

    fn read(&mut self, byte_count: usize) -> Result<Vec<u8>, Thrown> {
        let socket = self.get_socket()?;
        let mut buffer = vec![0; byte_count];
        let read = socket.read(&mut buffer).unwrap_or(0);
        buffer.truncate(read);
        Ok(buffer)
    }

    fn close(&mut self) {
        self.socket = None;
    }

    fn is_closed(&self) -> bool {
        self.socket.is_none()
    }

    fn get_connect_timeout(&self) -> i64 {
        self.connect_timeout
    }

    fn set_connect_timeout(&mut self, timeout: i64) -> Result<(), Thrown> {
        if !self.is_closed() {
            return Err(open_connection_error());
        }
        self.connect_timeout = timeout;
        Ok(())
    }

    fn get_context(&self) -> PhpArray {
        self.context.clone()
    }

    fn set_context(&mut self, context: PhpArray) -> Result<(), Thrown> {
        if !self.is_closed() {
            return Err(open_connection_error());
        }
        self.context = context;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
    use rstest::{fixture, rstest};

    use super::*;

    /// A certificate for `localhost`, and the same from an authority that
    /// nobody trusts.
    struct Certificates {
        self_signed: CertificateDer<'static>,
        expired: CertificateDer<'static>,
        from_unknown_authority: CertificateDer<'static>,
    }

    #[fixture]
    fn certificates() -> Certificates {
        let key = KeyPair::generate().expect("a key");
        let params = || CertificateParams::new(["localhost".to_owned()]).expect("parameters");
        let self_signed = params().self_signed(&key).expect("a certificate");
        let mut old = params();
        old.not_after = rcgen::date_time_ymd(2001, 1, 1);
        let expired = old.self_signed(&key).expect("a certificate");
        let mut authority = CertificateParams::new([]).expect("parameters");
        authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let authority =
            CertifiedIssuer::self_signed(authority, KeyPair::generate().expect("a key"))
                .expect("an authority");
        let signed = params().signed_by(&key, &authority).expect("a certificate");
        Certificates {
            self_signed: self_signed.der().clone(),
            expired: expired.der().clone(),
            from_unknown_authority: signed.der().clone(),
        }
    }

    #[expect(
        clippy::disallowed_types,
        reason = "rustls takes its provider and roots as Arcs"
    )]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "one flag per `ssl` context option"
    )]
    fn verify(
        certificate: &CertificateDer<'_>,
        name: &str,
        allow_self_signed: bool,
        verify_peer_name: bool,
    ) -> bool {
        let provider = Arc::new(aws_lc_rs::default_provider());
        let roots = RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        let verifier = Verifier {
            webpki: WebPkiServerVerifier::builder_with_provider(
                Arc::new(roots),
                Arc::clone(&provider),
            )
            .build()
            .expect("a verifier"),
            provider,
            verify_peer: true,
            allow_self_signed,
            verify_peer_name,
        };
        let name = ServerName::try_from(name.to_owned()).expect("a name");
        verifier
            .verify_server_cert(certificate, &[], &name, &[], UnixTime::now())
            .is_ok()
    }

    #[rstest]
    #[case::self_signed_is_refused_by_default(false, true, "localhost", false)]
    #[case::self_signed_is_accepted_when_allowed(true, true, "localhost", true)]
    #[case::self_signed_for_another_name_is_refused(true, true, "example.com", false)]
    #[case::self_signed_for_another_name_without_name_check(true, false, "example.com", true)]
    fn allow_self_signed_accepts_a_self_signed_certificate(
        certificates: Certificates,
        #[case] allow_self_signed: bool,
        #[case] verify_peer_name: bool,
        #[case] name: &str,
        #[case] accepted: bool,
    ) {
        assert_eq!(
            verify(
                &certificates.self_signed,
                name,
                allow_self_signed,
                verify_peer_name
            ),
            accepted
        );
    }

    #[rstest]
    fn allow_self_signed_still_refuses_an_unknown_authority(certificates: Certificates) {
        assert!(!verify(
            &certificates.from_unknown_authority,
            "localhost",
            true,
            true
        ));
    }

    #[rstest]
    fn allow_self_signed_still_refuses_an_expired_certificate(certificates: Certificates) {
        assert!(!verify(&certificates.expired, "localhost", true, true));
    }
}
