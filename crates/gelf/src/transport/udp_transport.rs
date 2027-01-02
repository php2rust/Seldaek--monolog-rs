//! `Gelf\Transport\UdpTransport`: a message in one datagram, or in GELF
//! chunks when it is larger than the chunk size.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/UdpTransport.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, Thrown};

use super::{AbstractTransport, SocketClient, StreamSocketClient, TransportInterface, lock};
use crate::MessageInterface;
use crate::encoder::{CompressedJsonEncoder, SharedEncoder, shared_encoder};

/// `CHUNK_GELF_ID`: the GELF chunk magic bytes.
const CHUNK_GELF_ID: [u8; 2] = [0x1e, 0x0f];
/// `CHUNK_MAX_COUNT`, as per the GELF spec.
const CHUNK_MAX_COUNT: usize = 128;
/// `CHUNK_HEADER_LENGTH`: GELF ID (2b), id (8b), sequence (2b).
const CHUNK_HEADER_LENGTH: usize = 12;
/// `DEFAULT_HOST`.
const DEFAULT_HOST: &str = "127.0.0.1";
/// `DEFAULT_PORT`.
const DEFAULT_PORT: i64 = 12201;

/// `UdpTransport`: a message in one datagram, or in GELF chunks when it is
/// larger than the chunk size.
#[derive(Debug)]
pub struct UdpTransport {
    transport: AbstractTransport,
    socket_client: Mutex<Box<dyn SocketClient>>,
    chunk_size: usize,
}

impl UdpTransport {
    /// `UdpTransport::CHUNK_SIZE_LAN`: in bytes, for a local network with jumbo
    /// frames.
    pub const CHUNK_SIZE_LAN: usize = 8154;
    /// `UdpTransport::CHUNK_SIZE_WAN`: in bytes, safe on the internet.
    pub const CHUNK_SIZE_WAN: usize = 1420;

    /// `new UdpTransport($host, $port, $chunkSize)`: an empty host or
    /// port 0 is the default. A chunk size of 0 disables chunking; one
    /// that leaves no room after the chunk header is an
    /// `InvalidArgumentException`.
    pub fn new(host: &str, port: i64, chunk_size: usize) -> Result<Self, Thrown> {
        // allow NULL-like values for fallback on default
        let host = if host.is_empty() || host == "0" {
            DEFAULT_HOST
        } else {
            host
        };
        let port = if port == 0 { DEFAULT_PORT } else { port };
        if chunk_size > 0 && chunk_size <= CHUNK_HEADER_LENGTH {
            return Err(Thrown::new(
                "InvalidArgumentException",
                format!(
                    "Chunk-size has to exceed {CHUNK_HEADER_LENGTH} which is the number of bytes reserved for the chunk-header"
                ),
                0,
            ));
        }
        Ok(Self {
            transport: AbstractTransport::new(shared_encoder(CompressedJsonEncoder::default())),
            socket_client: Mutex::new(Box::new(StreamSocketClient::new(
                "udp",
                host,
                port,
                PhpArray::new(),
            ))),
            chunk_size,
        })
    }

    /// Replaces the socket client, as PHPUnit's tests replace the
    /// `socketClient` property.
    pub fn set_socket_client(&self, socket_client: Box<dyn SocketClient>) {
        *lock(&self.socket_client) = socket_client;
    }

    /// `setMessageEncoder($encoder)`.
    pub fn set_message_encoder(&self, encoder: SharedEncoder) -> &Self {
        self.transport.set_message_encoder(encoder);
        self
    }

    /// `getMessageEncoder()`.
    pub fn get_message_encoder(&self) -> SharedEncoder {
        self.transport.get_message_encoder()
    }

    /// `sendMessageInChunks($rawMessage)`: the number of chunks; more
    /// than 128 is a `RuntimeException`. The 8-byte message id is
    /// random (PHP takes it from an MD5 of `uniqid()`).
    fn send_message_in_chunks(&self, raw_message: &[u8]) -> Result<usize, Thrown> {
        let length = self.chunk_size - CHUNK_HEADER_LENGTH;
        // split to chunks
        let chunks: Vec<&[u8]> = raw_message.chunks(length).collect();
        let num_chunks = chunks.len();
        if num_chunks > CHUNK_MAX_COUNT {
            return Err(Thrown::new(
                "RuntimeException",
                format!("Message is too big. Chunk count exceeds {CHUNK_MAX_COUNT}"),
                0,
            ));
        }
        // generate a random 8byte-message-id
        let mut message_id = [0_u8; 8];
        getrandom::fill(&mut message_id)
            .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))?;
        let mut client = lock(&self.socket_client);
        for (idx, chunk) in chunks.iter().enumerate() {
            let mut data = Vec::with_capacity(CHUNK_HEADER_LENGTH + chunk.len());
            data.extend_from_slice(&CHUNK_GELF_ID); // GELF chunk magic bytes
            data.extend_from_slice(&message_id); // unique message id
            // sequence information: pack('CC', $idx, $numChunks)
            data.push(u8::try_from(idx).unwrap_or(u8::MAX));
            data.push(u8::try_from(num_chunks).unwrap_or(u8::MAX));
            data.extend_from_slice(chunk); // chunk-data
            client.write(&data)?;
        }
        drop(client);
        Ok(num_chunks)
    }
}

impl TransportInterface for UdpTransport {
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown> {
        let raw_message = self.get_message_encoder().encode(message)?;
        // test if we need to split the message to multiple chunks
        // chunkSize == 0 allows for an unlimited packet-size, and therefore
        // disables chunking
        if self.chunk_size > 0 && raw_message.len() > self.chunk_size {
            return self.send_message_in_chunks(&raw_message);
        }
        // send message in one packet
        lock(&self.socket_client).write(&raw_message)?;
        Ok(1)
    }
}
