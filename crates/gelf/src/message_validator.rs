//! `Gelf\MessageValidator` and `Gelf\MessageValidatorInterface`: checks
//! a message against the GELF spec of its version.
//!
//! Upstream: graylog2/gelf-php src/Gelf/MessageValidator.php src/Gelf/MessageValidatorInterface.php

use std::fmt;

use php2rs_compatibility_tools::value::{Key, Thrown};

use crate::MessageInterface;

/// `MessageValidatorInterface`: checks a message against the GELF specification
/// of its version.
pub trait MessageValidatorInterface: fmt::Debug + Send + Sync {
    /// `validate($message, &$reason)`: whether the message is valid;
    /// when it is not, `reason` says why.
    fn validate(&self, message: &dyn MessageInterface, reason: &mut String)
    -> Result<bool, Thrown>;
}

/// `MessageValidator`: GELF 1.0 and 1.1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MessageValidator;

impl MessageValidator {
    /// `validate0100($message, &$reason)`: the rules of GELF 1.0.
    pub fn validate0100(message: &dyn MessageInterface, reason: &mut String) -> bool {
        if Self::is_empty(message.get_host().as_bytes()) {
            "host not set".clone_into(reason);
            return false;
        }
        let short_message = message.get_short_message();
        if Self::is_empty(
            short_message
                .as_ref()
                .map_or(&[][..], |text| text.as_bytes()),
        ) {
            "short-message not set".clone_into(reason);
            return false;
        }
        if Self::is_empty(message.get_version().as_bytes()) {
            "version not set".clone_into(reason);
            return false;
        }
        if message.has_additional("id") {
            "additional field 'id' is not allowed".clone_into(reason);
            return false;
        }
        true
    }

    /// `validate0101($message, &$reason)`: 1.0, and additional keys of
    /// word characters, dots and dashes only.
    pub fn validate0101(message: &dyn MessageInterface, reason: &mut String) -> bool {
        // 1.1 incorporates 1.0 validation standard
        if !Self::validate0100(message, reason) {
            return false;
        }
        for key in message.get_all_additionals().keys() {
            let key = match key {
                Key::Int(index) => index.to_string(),
                Key::Str(name) => String::from_utf8_lossy(name.as_bytes()).into_owned(),
            };
            let valid = key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'));
            if !valid {
                *reason = format!("additional key '{key}' contains invalid characters");
                return false;
            }
        }
        true
    }

    /// `MessageValidator::isEmpty($scalar)`: an empty string.
    pub const fn is_empty(scalar: &[u8]) -> bool {
        scalar.is_empty()
    }
}

impl MessageValidatorInterface for MessageValidator {
    /// A version other than 1.0 and 1.1 is a `RuntimeException`.
    fn validate(
        &self,
        message: &dyn MessageInterface,
        reason: &mut String,
    ) -> Result<bool, Thrown> {
        match message.get_version().as_str() {
            "1.0" => Ok(Self::validate0100(message, reason)),
            "1.1" => Ok(Self::validate0101(message, reason)),
            version => Err(Thrown::new(
                "RuntimeException",
                format!("No validator for message version '{version}'"),
                0,
            )),
        }
    }
}
