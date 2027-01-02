//! `SlackWebhookHandler`: posts records to a Slack incoming webhook.
//!
//! PHP throws `MissingExtensionException` without the curl extension;
//! the HTTP client is always there, so that error cannot happen.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SlackWebhookHandler.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::curl::{self, CurlRequest, SharedCurlClient, UreqClient};
use super::slack::SlackRecord;
use super::{AbstractHandler, SlackOptions};
use crate::shared::lock;
use crate::{LogRecord, SharedFormatter, shared, utils};

/// `SlackWebhookHandler`: posts records to a Slack incoming webhook.
#[derive(Debug)]
pub struct SlackWebhookHandler {
    base: AbstractHandler,
    webhook_url: String,
    slack_record: Mutex<SlackRecord>,
    client: SharedCurlClient,
}

impl SlackWebhookHandler {
    /// `new SlackWebhookHandler($webhookUrl, $channel, $username, ...)`.
    /// The options' `socket` holds only `$level` and `$bubble` here.
    pub fn new(
        webhook_url: &str,
        channel: Option<&str>,
        options: SlackOptions,
    ) -> Result<Self, Thrown> {
        Self::with_client(webhook_url, channel, options, shared(UreqClient::default()))
    }

    /// [`Self::new`] with the client that sends the requests.
    pub fn with_client(
        webhook_url: &str,
        channel: Option<&str>,
        options: SlackOptions,
        client: SharedCurlClient,
    ) -> Result<Self, Thrown> {
        let slack_record = options.slack_record(channel);
        Ok(Self {
            base: AbstractHandler::new(options.socket.level, options.socket.bubble)?,
            webhook_url: webhook_url.to_owned(),
            slack_record: Mutex::new(slack_record),
            client,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getSlackRecord()`: a copy of the current settings.
    pub fn get_slack_record(&self) -> SlackRecord {
        lock(&self.slack_record).clone()
    }

    /// `getWebhookUrl()`.
    pub fn get_webhook_url(&self) -> &str {
        &self.webhook_url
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

impl AbstractProcessingHandler for SlackWebhookHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    /// `setFormatter($formatter)`: also the `SlackRecord`'s.
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        self.base.set_formatter(formatter.clone());
        lock(&self.slack_record).set_formatter(Some(formatter));
        Ok(())
    }

    /// `getFormatter()`: also given to the `SlackRecord`.
    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        let formatter = self.base.get_formatter(|| self.get_default_formatter())?;
        lock(&self.slack_record).set_formatter(Some(formatter.clone()));
        Ok(formatter)
    }

    /// `write($record)`: the Slack payload as JSON, posted with
    /// `Curl\Util::execute()`.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let post_data = self.get_slack_record().get_slack_data(&record)?;
        let post_string = utils::json_encode(&Value::Array(post_data), None, false)?;
        let request = CurlRequest {
            url: self.webhook_url.clone(),
            headers: vec!["Content-type: application/json".to_owned()],
            post_fields: post_string.into_bytes(),
        };
        curl::execute(self.client.as_ref(), &request, 5)?;
        Ok(())
    }
}

processing_handler!(SlackWebhookHandler, reset = reset_handler);
