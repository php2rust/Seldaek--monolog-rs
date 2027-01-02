//! `SqsHandler`: sends each formatted record as a message to an Amazon
//! SQS queue.
//!
//! PHP takes aws-sdk-php's `SqsClient`. Here the client is the
//! [`SqsClient`] trait. With the `sqs` feature, [`AwsSqsClient`] sends
//! the message with the `aws-sdk-sqs` crate.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SqsHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::{Level, LevelSpec, LogRecord, utils};

/// `MAX_MESSAGE_SIZE`: 256 KB.
pub const MAX_MESSAGE_SIZE: usize = 262_144;
/// `HEAD_MESSAGE_SIZE`: 100 KB.
pub const HEAD_MESSAGE_SIZE: usize = 102_400;

/// aws-sdk-php's `SqsClient`: `sendMessage()`.
pub trait SqsClient: Send + Sync {
    /// `sendMessage(['QueueUrl' => $queueUrl, 'MessageBody' => $body])`.
    fn send_message(&self, queue_url: &str, message_body: &[u8]) -> Result<(), Thrown>;
}

impl fmt::Debug for dyn SqsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SqsClient")
    }
}

/// `new SqsHandler($sqsClient, $queueUrl, $level, $bubble)`: sends each
/// formatted record as a message to an Amazon SQS queue.
#[derive(Debug)]
pub struct SqsHandler {
    base: AbstractHandler,
    client: Box<dyn SqsClient>,
    queue_url: String,
}

impl SqsHandler {
    /// `new SqsHandler($sqsClient, $queueUrl)`: level `Debug`.
    pub fn new(client: Box<dyn SqsClient>, queue_url: &str) -> Result<Self, Thrown> {
        Self::with_level(client, queue_url, Level::Debug, true)
    }

    /// `new SqsHandler($sqsClient, $queueUrl, $level, $bubble)`.
    pub fn with_level(
        client: Box<dyn SqsClient>,
        queue_url: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            client,
            queue_url: queue_url.to_owned(),
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `close()`: nothing to close.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

impl AbstractProcessingHandler for SqsHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    /// `write($record)`: an `InvalidArgumentException` when the record is
    /// not formatted as a string; a body of 256 KB or more is cut to its
    /// first 100 KB.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let Value::String(formatted) = &record.formatted else {
            return Err(Thrown::new(
                "InvalidArgumentException",
                format!(
                    "SqsHandler accepts only formatted records as a string{}",
                    utils::get_record_message_for_exception(&record)
                ),
                0,
            ));
        };
        let mut message_body = formatted.as_bytes();
        if message_body.len() >= MAX_MESSAGE_SIZE {
            message_body = utils::substr(message_body, 0, Some(HEAD_MESSAGE_SIZE));
        }
        self.client.send_message(&self.queue_url, message_body)
    }
}

processing_handler!(SqsHandler, reset = reset_handler);

#[cfg(feature = "sqs")]
pub use self::aws::AwsSqsClient;

/// The `aws-sdk-sqs` client.
#[cfg(feature = "sqs")]
mod aws {
    use aws_sdk_sqs::Client;
    use php2rs_compatibility_tools::value::Thrown;
    use tokio::runtime::{Builder, Runtime};

    use super::SqsClient;

    /// An `aws-sdk-sqs` client, with the runtime that runs its requests.
    #[derive(Debug)]
    pub struct AwsSqsClient {
        client: Client,
        runtime: Runtime,
    }

    impl AwsSqsClient {
        /// A client that sends its requests on a runtime of its own.
        pub fn new(client: Client) -> Result<Self, Thrown> {
            let runtime = Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))?;
            Ok(Self { client, runtime })
        }
    }

    impl SqsClient for AwsSqsClient {
        /// SQS message bodies are text: bytes that are not UTF-8 are
        /// replaced.
        fn send_message(&self, queue_url: &str, message_body: &[u8]) -> Result<(), Thrown> {
            self.runtime
                .block_on(
                    self.client
                        .send_message()
                        .queue_url(queue_url)
                        .message_body(String::from_utf8_lossy(message_body))
                        .send(),
                )
                .map(|_| ())
                .map_err(|error| {
                    Thrown::new("Aws\\Sqs\\Exception\\SqsException", error.to_string(), 0)
                })
        }
    }
}
