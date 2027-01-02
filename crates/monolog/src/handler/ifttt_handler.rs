//! `IFTTTHandler`: triggers an IFTTT Maker event with the channel, the
//! level name and the message of each record.
//!
//! PHP checks that the curl extension is loaded; the requests here go
//! through a [`CurlClient`], so there is nothing to check.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/IFTTTHandler.php
//!
//! [`CurlClient`]: super::curl::CurlClient

use php2rs_compatibility_tools::value::{PhpArray, Thrown};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::curl::{self, CurlRequest, SharedCurlClient, UreqClient};
use crate::{Level, LevelSpec, LogRecord, shared, utils};

/// `new IFTTTHandler($eventName, $secretKey, $level, $bubble)`: triggers an
/// IFTTT Maker event with the channel, the level name and the message of each
/// record.
#[derive(Debug)]
pub struct IftttHandler {
    base: AbstractHandler,
    event_name: String,
    secret_key: String,
    client: SharedCurlClient,
}

impl IftttHandler {
    /// `new IFTTTHandler($eventName, $secretKey)`: level `Error`.
    pub fn new(event_name: &str, secret_key: &str) -> Result<Self, Thrown> {
        Self::with_level(event_name, secret_key, Level::Error, true)
    }

    /// `new IFTTTHandler($eventName, $secretKey, $level, $bubble)`.
    pub fn with_level(
        event_name: &str,
        secret_key: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Self::with_client(
            event_name,
            secret_key,
            level,
            bubble,
            shared(UreqClient::default()),
        )
    }

    /// [`Self::with_level`] with the client that sends the requests.
    pub fn with_client(
        event_name: &str,
        secret_key: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
        client: SharedCurlClient,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            event_name: event_name.to_owned(),
            secret_key: secret_key.to_owned(),
            client,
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

impl AbstractProcessingHandler for IftttHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    /// `write($record)`: posts `value1` (channel), `value2` (level name)
    /// and `value3` (message) as JSON.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let mut post_data = PhpArray::new();
        post_data.insert("value1", record.channel.as_str().into());
        post_data.insert("value2", record.level.get_name().into());
        post_data.insert("value3", record.message.as_str().into());
        let post_string = utils::json_encode(&post_data.into(), None, false)?;
        let request = CurlRequest {
            url: format!(
                "https://maker.ifttt.com/trigger/{}/with/key/{}",
                self.event_name, self.secret_key
            ),
            headers: vec!["Content-Type: application/json".to_owned()],
            post_fields: post_string.into_bytes(),
        };
        curl::execute(self.client.as_ref(), &request, 5)?;
        Ok(())
    }
}

processing_handler!(IftttHandler, reset = reset_handler);
