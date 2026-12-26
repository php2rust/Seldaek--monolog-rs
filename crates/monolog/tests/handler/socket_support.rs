//! `setMockHandler()` of `SocketHandlerTest` and the socket handler tests
//! that build on it: a transport whose stream is PHP's `php://memory`,
//! with the protected stream methods replaceable as PHPUnit mocks them.
//!
//! Upstream: none

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use php2rs_seldaek_monolog::handler::socket::{SocketError, SocketStream, SocketTransport};

/// `fwrite()` replaced: the bytes written, `None` for false.
pub type Fwrite = Arc<dyn Fn(&[u8], &Memory) -> Option<usize> + Send + Sync>;

/// `$this->res`: `fopen('php://memory', 'a')`.
#[derive(Debug, Default)]
pub struct Memory {
    /// What was written.
    pub data: Mutex<Vec<u8>>,
    /// `fclose($res)` ran.
    pub closed: AtomicBool,
    /// Calls of `fwrite()`.
    pub writes: AtomicUsize,
    /// Calls of `streamGetMetadata()`.
    pub metadata_calls: AtomicUsize,
}

impl Memory {
    /// `fclose($res)`.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    /// `is_resource($res)`.
    pub fn is_resource(&self) -> bool {
        !self.closed.load(Ordering::SeqCst)
    }

    /// What was written, as text.
    pub fn contents(&self) -> String {
        String::from_utf8_lossy(&self.data.lock().unwrap()).into_owned()
    }

    /// `fseek($res, 0); fread($res, 1024)`.
    pub fn read_1024(&self) -> Vec<u8> {
        let data = self.data.lock().unwrap();
        data[..data.len().min(1024)].to_vec()
    }
}

/// The mocked methods of `setMockHandler()`.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one mocked method's answer"
)]
pub struct MockTransport {
    /// The memory stream every open returns.
    pub memory: Arc<Memory>,
    /// `fsockopen()` returns false.
    pub fsockopen_fails: bool,
    /// `pfsockopen()` returns false.
    pub pfsockopen_fails: bool,
    /// What `streamSetTimeout()` returns.
    pub set_timeout: bool,
    /// What `streamSetChunkSize()` returns.
    pub set_chunk_size: bool,
    /// `fwrite()`, when replaced.
    pub fwrite: Option<Fwrite>,
    /// `streamGetMetadata()['timed_out']`, when replaced.
    pub timed_out: Option<bool>,
    /// Calls of `fsockopen()` and `pfsockopen()`.
    pub opens: Arc<AtomicUsize>,
}

impl Default for MockTransport {
    fn default() -> Self {
        Self {
            memory: Arc::new(Memory::default()),
            fsockopen_fails: false,
            pfsockopen_fails: false,
            set_timeout: true,
            set_chunk_size: true,
            fwrite: None,
            timed_out: None,
            opens: Arc::new(AtomicUsize::new(0)),
        }
    }
}

impl SocketTransport for MockTransport {
    fn open(
        &self,
        _connection_string: &str,
        persistent: bool,
        _timeout: f64,
    ) -> Result<Box<dyn SocketStream>, SocketError> {
        self.opens.fetch_add(1, Ordering::SeqCst);
        // PHPUnit's mocked `closeSocket()` leaves `$this->res` open, so
        // each open goes on writing to it.
        self.memory.closed.store(false, Ordering::SeqCst);
        if (persistent && self.pfsockopen_fails) || (!persistent && self.fsockopen_fails) {
            return Err(SocketError {
                errno: 0,
                errstr: String::new(),
            });
        }
        Ok(Box::new(MemoryStream {
            transport: self.clone(),
        }))
    }
}

/// The resource the mocked `fsockopen()` returns.
struct MemoryStream {
    transport: MockTransport,
}

impl SocketStream for MemoryStream {
    fn set_timeout(&mut self, _timeout: Duration) -> bool {
        self.transport.set_timeout
    }

    fn set_chunk_size(&mut self, _size: usize) -> bool {
        self.transport.set_chunk_size
    }

    fn write(&mut self, data: &[u8]) -> Option<usize> {
        let memory = &self.transport.memory;
        memory.writes.fetch_add(1, Ordering::SeqCst);
        if let Some(fwrite) = &self.transport.fwrite {
            return fwrite(data, memory);
        }
        if !memory.is_resource() {
            return None;
        }
        memory.data.lock().unwrap().extend_from_slice(data);
        Some(data.len())
    }

    fn timed_out(&self) -> Option<bool> {
        let memory = &self.transport.memory;
        memory.metadata_calls.fetch_add(1, Ordering::SeqCst);
        Some(self.transport.timed_out.unwrap_or(false))
    }

    fn eof(&mut self) -> bool {
        !self.transport.memory.is_resource()
    }
}

impl Drop for MemoryStream {
    fn drop(&mut self) {
        self.transport.memory.close();
    }
}
