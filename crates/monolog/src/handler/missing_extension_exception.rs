//! `MissingExtensionException`: thrown when a handler needs a PHP
//! extension or a library that is not there.
//!
//! Errors are [`Thrown`] values with a class name. Most Rust handlers
//! need no extension; the ones whose backend may be missing (say
//! `FrankenPhpHandler`) throw this class.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/MissingExtensionException.php

use php2rs_compatibility_tools::value::Thrown;

/// The class name, `Monolog\Handler\MissingExtensionException`.
pub const MISSING_EXTENSION_EXCEPTION: &str = "Monolog\\Handler\\MissingExtensionException";

/// `new MissingExtensionException($message)`.
pub fn missing_extension_exception(message: impl Into<String>) -> Thrown {
    Thrown::new(MISSING_EXTENSION_EXCEPTION, message.into(), 0)
}
