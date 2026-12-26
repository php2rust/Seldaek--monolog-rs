//! PHP `Throwable` objects in a record's context.
//!
//! Formatters read an exception's class, message, code, file and line,
//! its trace and its previous exception; [`ThrowableObject`] holds them,
//! so a [`Thrown`] (or any Rust error) can go into a context as a PHP
//! value.
//!
//! Rust errors have no file, line or trace. A [`Thrown`] becomes an object
//! with an empty file, line 0 and an empty trace, unless they are set with
//! [`ThrowableObject::at`] and [`ThrowableObject::with_trace`].
//!
//! Upstream: none

use std::error::Error;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// One frame of `getTrace()`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Frame {
    /// `$frame['file']`, when the frame has one.
    pub file: Option<String>,
    /// `$frame['line']`, when the frame has one.
    pub line: Option<i64>,
    /// `$frame['function']`.
    pub function: String,
    /// `$frame['class']`, when the frame has one.
    pub class: Option<String>,
    /// `$frame['type']` (`->` or `::`), when the frame has one.
    pub call_type: Option<String>,
}

impl Frame {
    /// The frame as `getTrace()` gives it: `file`, `line`, `function`,
    /// `class` and `type`, each only when the frame has it.
    pub fn to_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        if let Some(file) = &self.file {
            array.insert("file", file.as_str().into());
        }
        if let Some(line) = self.line {
            array.insert("line", line.into());
        }
        array.insert("function", self.function.as_str().into());
        if let Some(class) = &self.class {
            array.insert("class", class.as_str().into());
        }
        if let Some(call_type) = &self.call_type {
            array.insert("type", call_type.as_str().into());
        }
        array
    }
}

/// A PHP exception object: `getMessage()`, `getCode()`, `getFile()`,
/// `getLine()`, `getTrace()`, `getTraceAsString()` and `getPrevious()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ThrowableObject {
    thrown: Thrown,
    file: String,
    line: i64,
    trace: Vec<Frame>,
    previous: Option<Box<Self>>,
    severity: Option<i64>,
    properties: PhpArray,
}

impl ThrowableObject {
    /// An exception object for `thrown`, with its chain of previous
    /// exceptions.
    pub fn new(thrown: Thrown) -> Self {
        let previous = thrown
            .previous
            .as_deref()
            .map(|previous| Box::new(Self::new(previous.clone())));
        Self {
            thrown,
            file: String::new(),
            line: 0,
            trace: Vec::new(),
            previous,
            severity: None,
            properties: PhpArray::new(),
        }
    }

    /// An exception object for a Rust error: a [`Thrown`] keeps its class
    /// and code; any other error is an `Exception` with code 0. The
    /// error's `source()` chain becomes the previous exceptions.
    pub fn from_error(error: &(dyn Error + 'static)) -> Self {
        let thrown = error
            .downcast_ref::<Thrown>()
            .cloned()
            .unwrap_or_else(|| Thrown::new("Exception", error.to_string(), 0));
        let mut object = Self::new(thrown);
        if object.previous.is_none()
            && let Some(source) = error.source()
        {
            object.previous = Some(Box::new(Self::from_error(source)));
        }
        object
    }

    /// The same exception, thrown at `file`:`line`.
    #[must_use]
    pub fn at(mut self, file: impl Into<String>, line: i64) -> Self {
        self.file = file.into();
        self.line = line;
        self
    }

    /// The same exception, with `trace` as `getTrace()`.
    #[must_use]
    pub fn with_trace(mut self, trace: Vec<Frame>) -> Self {
        self.trace = trace;
        self
    }

    /// The same exception as an `ErrorException` with `severity` as
    /// `getSeverity()`.
    #[must_use]
    pub const fn with_severity(mut self, severity: i64) -> Self {
        self.severity = Some(severity);
        self
    }

    /// `ErrorException::getSeverity()`, for an `ErrorException`.
    pub const fn severity(&self) -> Option<i64> {
        self.severity
    }

    /// The same exception, with the public property `name` set to
    /// `value`, as `SoapFault`'s `faultcode`, `faultactor` and `detail`.
    #[must_use]
    pub fn with_property(mut self, name: &str, value: Value) -> Self {
        self.properties.insert(name, value);
        self
    }

    /// The same exception, with `previous` as `getPrevious()`.
    #[must_use]
    pub fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    /// The exception as a PHP value.
    pub fn object(self) -> Value {
        Value::new_object(self)
    }

    /// The exception a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>(),
            _ => None,
        }
    }

    /// `get_class($e)`.
    pub fn class(&self) -> &str {
        &self.thrown.class
    }

    /// `getMessage()`, lossy for bytes that are not UTF-8.
    pub fn message(&self) -> String {
        self.thrown.message.to_string_lossy().into_owned()
    }

    /// `getCode()`.
    pub const fn code(&self) -> i64 {
        self.thrown.code
    }

    /// `getFile()`.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// `getLine()`.
    pub const fn line(&self) -> i64 {
        self.line
    }

    /// `getTrace()`.
    pub fn trace(&self) -> &[Frame] {
        &self.trace
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Self> {
        self.previous.as_deref()
    }

    /// The exception as a [`Thrown`].
    pub const fn thrown(&self) -> &Thrown {
        &self.thrown
    }

    /// `getTraceAsString()`: `#<n> <file>(<line>): <call>()` per frame,
    /// then `#<n> {main}`. Arguments are not kept, so calls show `()`.
    pub fn trace_as_string(&self) -> String {
        let mut lines = Vec::with_capacity(self.trace.len() + 1);
        for (index, frame) in self.trace.iter().enumerate() {
            let location = match (&frame.file, frame.line) {
                (Some(file), Some(line)) => format!("{file}({line})"),
                _ => "[internal function]".to_owned(),
            };
            let call = match (&frame.class, &frame.call_type) {
                (Some(class), Some(call_type)) => format!("{class}{call_type}{}", frame.function),
                (Some(class), None) => format!("{class}::{}", frame.function),
                _ => frame.function.clone(),
            };
            lines.push(format!("#{index} {location}: {call}()"));
        }
        lines.push(format!("#{} {{main}}", self.trace.len()));
        lines.join("\n")
    }
}

impl PhpObject for ThrowableObject {
    fn class(&self) -> &str {
        &self.thrown.class
    }

    /// The public properties: none, except the ones set with
    /// [`ThrowableObject::with_property`].
    fn properties(&self) -> PhpArray {
        self.properties.clone()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case("Throwable")
            || class.eq_ignore_ascii_case(&self.thrown.class)
            || (class.eq_ignore_ascii_case("Exception")
                && !self.thrown.class.eq_ignore_ascii_case("Error")
                && !self.thrown.class.ends_with("Error"))
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::String(self.thrown.message.clone()),
            "getcode" => self.code().into(),
            "getfile" => self.file.as_str().into(),
            "getline" => self.line.into(),
            "getseverity" if self.severity.is_some() => self.severity.unwrap_or_default().into(),
            "gettrace" => Value::Array(PhpArray::list(
                self.trace
                    .iter()
                    .map(|frame| Value::Array(frame.to_array())),
            )),
            "gettraceasstring" => self.trace_as_string().into(),
            "getprevious" => self
                .previous
                .as_deref()
                .map_or(Value::Null, |previous| previous.clone().object()),
            _ => return None,
        }))
    }
}

impl From<Thrown> for ThrowableObject {
    fn from(thrown: Thrown) -> Self {
        Self::new(thrown)
    }
}
