//! AbstractProcessingHandlerTest.php at monolog/monolog e371dd28. Names
//! and assertions are PHPUnit's; the mocked abstract class is a handler
//! with an empty `write()`. `WebProcessor` is not ported yet, so
//! `testProcessRecord` uses a processor that adds the same six extra
//! fields.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/AbstractProcessingHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::{
    AbstractHandler, AbstractProcessingHandler, FormattableHandlerInterface, HandlerInterface,
    ProcessableHandlerInterface, handle_processing,
};
use php2rs_seldaek_monolog::{Level, LogRecord, SharedFormatter, SharedProcessor, processor};

use crate::support::{get_record, record};

struct Handler {
    base: AbstractHandler,
    written: Mutex<Vec<LogRecord>>,
    bubble_override: Option<bool>,
}

impl Handler {
    fn new(level: Level, bubble: bool) -> Self {
        Self {
            base: AbstractHandler::new(level, bubble).unwrap(),
            written: Mutex::new(Vec::new()),
            bubble_override: None,
        }
    }
}

impl AbstractProcessingHandler for Handler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.written.lock().unwrap().push(record);
        Ok(())
    }

    fn get_bubble(&self) -> bool {
        self.bubble_override
            .unwrap_or_else(|| self.base.get_bubble())
    }
}

impl HandlerInterface for Handler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        handle_processing(self, record)
    }
}

impl FormattableHandlerInterface for Handler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        self.base.set_formatter(formatter);
        Ok(())
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        AbstractProcessingHandler::get_formatter(self)
    }
}

impl ProcessableHandlerInterface for Handler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

#[test]
fn testConstructAndGetSet() {
    let handler = Handler::new(Level::Warning, false);
    let formatter: SharedFormatter = Arc::new(LineFormatter::default());
    FormattableHandlerInterface::set_formatter(&handler, formatter.clone()).unwrap();
    assert!(Arc::ptr_eq(
        &formatter,
        &FormattableHandlerInterface::get_formatter(&handler).unwrap()
    ));
}

#[test]
fn testHandleLowerLevelMessage() {
    let handler = Handler::new(Level::Warning, true);
    assert!(!handler.handle(get_record(Level::Debug, "test")).unwrap());
}

#[test]
fn testHandleBubbling() {
    let handler = Handler::new(Level::Debug, true);
    assert!(!handler.handle(record()).unwrap());
}

#[test]
fn testHandleNotBubbling() {
    let handler = Handler::new(Level::Debug, false);
    assert!(handler.handle(record()).unwrap());
}

#[test]
fn testHandleIsFalseWhenNotHandled() {
    let handler = Handler::new(Level::Warning, false);
    assert_eq!(
        (true, false),
        (
            handler.handle(record()).unwrap(),
            handler.handle(get_record(Level::Debug, "test")).unwrap()
        )
    );
}

#[test]
fn testProcessRecord() {
    let handler = Handler::new(Level::Debug, true);
    handler.push_processor(Arc::new(processor::from_fn(|mut record: LogRecord| {
        for key in [
            "url",
            "ip",
            "http_method",
            "server",
            "referrer",
            "unique_id",
        ] {
            record.extra.insert(key, "".into());
        }
        Ok(record)
    })));
    handler.handle(record()).unwrap();
    let written = handler.written.lock().unwrap();
    assert_eq!(6, written[0].extra.len());
}

#[test]
fn testHandleRespectsGetBubbleOverride() {
    let mut handler = Handler::new(Level::Debug, false);
    handler.bubble_override = Some(true);
    assert!(!handler.handle(record()).unwrap());
}

#[test]
fn testPushPopProcessor() {
    let handler = Handler::new(Level::Debug, true);
    let processor1: SharedProcessor = Arc::new(processor::from_fn(Ok));
    let processor2: SharedProcessor = Arc::new(processor::from_fn(Ok));
    handler.push_processor(processor1.clone());
    handler.push_processor(processor2.clone());
    assert!(Arc::ptr_eq(&processor2, &handler.pop_processor().unwrap()));
    assert!(Arc::ptr_eq(&processor1, &handler.pop_processor().unwrap()));
    assert_eq!(
        handler.pop_processor().err().map(|e| e.class).as_deref(),
        Some("LogicException")
    );
}

#[test]
fn testGetFormatterInitializesDefault() {
    let handler = Handler::new(Level::Debug, true);
    let record = record();
    // assertInstanceOf(LineFormatter::class): it formats as one.
    assert_eq!(
        LineFormatter::default().format_line(&record).unwrap(),
        FormattableHandlerInterface::get_formatter(&handler)
            .unwrap()
            .format(&record)
            .unwrap()
            .to_php_string()
            .unwrap()
            .to_string_lossy()
    );
}
