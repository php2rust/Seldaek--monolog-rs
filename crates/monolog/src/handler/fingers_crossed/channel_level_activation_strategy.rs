//! `ChannelLevelActivationStrategy`: activates on records of a level or
//! more severe, with a level for each channel.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FingersCrossed/ChannelLevelActivationStrategy.php

use std::collections::HashMap;

use php2rs_compatibility_tools::value::Thrown;

use super::ActivationStrategyInterface;
use crate::{Level, LevelSpec, LogRecord};

/// `new ChannelLevelActivationStrategy($defaultActionLevel,
/// $channelToActionLevel)`: activates on records of a level or more severe,
/// with a level for each channel.
#[derive(Debug, Clone)]
pub struct ChannelLevelActivationStrategy {
    default_action_level: Level,
    channel_to_action_level: HashMap<String, Level>,
}

impl ChannelLevelActivationStrategy {
    /// `new ChannelLevelActivationStrategy($defaultActionLevel,
    /// $channelToActionLevel)`; `Psr\Log\InvalidArgumentException` for an
    /// unknown level.
    pub fn new<L: Into<LevelSpec>>(
        default_action_level: impl Into<LevelSpec>,
        channel_to_action_level: impl IntoIterator<Item = (String, L)>,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            default_action_level: default_action_level.into().to_level()?,
            channel_to_action_level: channel_to_action_level
                .into_iter()
                .map(|(channel, level)| Ok((channel, level.into().to_level()?)))
                .collect::<Result<_, Thrown>>()?,
        })
    }
}

impl ActivationStrategyInterface for ChannelLevelActivationStrategy {
    fn is_handler_activated(&self, record: &LogRecord) -> bool {
        let level = self
            .channel_to_action_level
            .get(&record.channel)
            .unwrap_or(&self.default_action_level);
        record.level.value() >= level.value()
    }
}
