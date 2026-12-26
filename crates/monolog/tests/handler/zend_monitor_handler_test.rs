//! ZendMonitorHandlerTest.php at monolog/monolog e371dd28.
//! `zend_monitor_custom_event()` is a test `ZendMonitor` that keeps its
//! calls (PHP skips these tests without Zend Server); the mocked
//! `getDefaultFormatter()` is a formatter set on the handler.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/ZendMonitorHandlerTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, NormalizerFormatter};
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, ZendMonitor, ZendMonitorHandler,
    ZendMonitorSeverity,
};
use php2rs_seldaek_monolog::{Level, LogRecord};

use crate::support::{array, record};

type Event = (String, String, PhpArray, ZendMonitorSeverity);

/// `zend_monitor_custom_event()`: keeps its calls.
#[derive(Debug, Default, Clone)]
struct RecordingMonitor {
    events: Arc<Mutex<Vec<Event>>>,
}

impl ZendMonitor for RecordingMonitor {
    fn custom_event(
        &self,
        class: &str,
        text: &str,
        user_data: &PhpArray,
        severity: ZendMonitorSeverity,
    ) {
        self.events.lock().unwrap().push((
            class.to_owned(),
            text.to_owned(),
            user_data.clone(),
            severity,
        ));
    }
}

/// The formatter mock: `format()` answers a fixed value.
#[derive(Debug)]
struct FixedFormatter(Value);

impl FormatterInterface for FixedFormatter {
    fn format(&self, _record: &LogRecord) -> Result<Value, Thrown> {
        Ok(self.0.clone())
    }

    fn format_batch(&self, _records: &[LogRecord]) -> Result<Value, Thrown> {
        Ok(Value::Null)
    }
}

fn zend_monitor_handler(monitor: &RecordingMonitor) -> ZendMonitorHandler {
    ZendMonitorHandler::new(Some(Box::new(monitor.clone())), Level::Debug, true).unwrap()
}

#[test]
fn testWrite() {
    let record = record();
    let formatter_result = array([("message", record.message.as_str().into())]);
    let monitor = RecordingMonitor::default();
    let zend_monitor = zend_monitor_handler(&monitor);
    zend_monitor
        .set_formatter(Arc::new(FixedFormatter(Value::Array(
            formatter_result.clone(),
        ))))
        .unwrap();

    zend_monitor.handle(record.clone()).unwrap();

    assert_eq!(
        monitor.events.lock().unwrap().clone(),
        vec![(
            record.level.get_name().to_owned(),
            record.message,
            formatter_result,
            ZendMonitorSeverity::Warning,
        )]
    );
}

#[test]
fn testGetDefaultFormatterReturnsNormalizerFormatter() {
    let zend_monitor = zend_monitor_handler(&RecordingMonitor::default());
    let formatter = zend_monitor.get_formatter().unwrap();
    assert!(
        formatter
            .as_any()
            .and_then(<dyn Any>::downcast_ref::<NormalizerFormatter>)
            .is_some()
    );
}
