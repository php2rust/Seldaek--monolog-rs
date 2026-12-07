//! `Monolog\Attribute`: the attributes that monolog-bundle reads.
//!
//! PHP reads them from classes and parameters through reflection; here
//! they are plain values that a container or bundle declares.
//!
//! Upstream: none

mod as_monolog_processor;
mod with_monolog_channel;

pub use self::as_monolog_processor::AsMonologProcessor;
pub use self::with_monolog_channel::WithMonologChannel;
