//! `RedactingFormatter`: wraps another formatter and masks secrets in
//! what it gets and in what it gives.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/RedactingFormatter.php

use std::cmp::Reverse;
use std::collections::HashSet;
use std::{ptr, slice, str};

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::json::{JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};

use super::{FormatterInterface, normalizer_formatter};
use crate::{LogRecord, SharedFormatter, utils};

/// How deep to walk the record and the output, mirrors
/// `NormalizerFormatter`'s default.
const MAX_DEPTH: usize = 9;

/// The options of `new RedactingFormatter(...)`, with PHP's defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactingOptions {
    /// `$sensitiveKeys`: the context and extra keys whose values are
    /// masked (case-insensitive).
    pub sensitive_keys: Vec<String>,
    /// `$patterns`: PCRE patterns masked in the formatted output, e.g.
    /// [`RedactingFormatter::TOKEN_PATTERN`].
    pub patterns: Vec<String>,
    /// `$mask`: the replacement token.
    pub mask: String,
    /// `$redactSensitiveParameters`: also read secrets from the object
    /// properties that match a `#[\SensitiveParameter]` constructor
    /// parameter.
    pub redact_sensitive_parameters: bool,
    /// `$minSecretLength`: the shortest secret removed from the output.
    pub min_secret_length: usize,
}

impl Default for RedactingOptions {
    fn default() -> Self {
        Self {
            sensitive_keys: [
                "password",
                "passwd",
                "pwd",
                "secret",
                "token",
                "api_key",
                "apikey",
                "authorization",
                "auth",
                "cookie",
            ]
            .map(str::to_owned)
            .to_vec(),
            patterns: Vec::new(),
            mask: "[REDACTED]".to_owned(),
            redact_sensitive_parameters: true,
            min_secret_length: 5,
        }
    }
}

/// `RedactingFormatter`: removes secrets before and after the wrapped
/// formatter runs.
///
/// It masks the values of sensitive keys in the record, then removes
/// those values, the sensitive object properties and the configured
/// patterns from the output. Sensitive keys are also looked for in the
/// public properties of objects and in what `jsonSerialize()` gives. If a pattern cannot be applied, the record
/// is dropped.
pub struct RedactingFormatter {
    formatter: SharedFormatter,
    /// Lowercased.
    sensitive_keys: Vec<Vec<u8>>,
    patterns: Vec<Pcre>,
    mask: Vec<u8>,
    redact_sensitive_parameters: bool,
    min_secret_length: usize,
}

impl RedactingFormatter {
    /// `TOKEN_PATTERN`: long token-like words (30+ alphanumerics,
    /// optionally prefixed like `api_key_`), very likely secrets. Opt-in,
    /// as it also matches hashes, UUIDs and base64.
    pub const TOKEN_PATTERN: &str = r"{\b(?:[a-z]+_)*[a-zA-Z0-9]{30,}\b}";

    /// `new RedactingFormatter($formatter, ...)`.
    ///
    /// An `InvalidArgumentException` when a pattern is not a valid PCRE
    /// regex.
    pub fn new(formatter: SharedFormatter, options: RedactingOptions) -> Result<Self, Thrown> {
        let mut patterns = Vec::with_capacity(options.patterns.len());
        for pattern in &options.patterns {
            let invalid = || {
                Thrown::new(
                    "InvalidArgumentException",
                    format!(
                        "Invalid redaction pattern provided to RedactingFormatter: {}",
                        String::from_utf8_lossy(&utils::var_export(&pattern.as_str().into()))
                    ),
                    0,
                )
            };
            let compiled = match Pcre::new(pattern.as_bytes()) {
                Ok(compiled) => compiled,
                Err(PcreError::Compile(_)) => return Err(invalid()),
                Err(unsupported @ PcreError::Unsupported(_)) => {
                    return Err(Thrown::new("LogicException", unsupported.to_string(), 0));
                }
            };
            if compiled.is_match(b"").is_err() {
                return Err(invalid());
            }
            patterns.push(compiled);
        }
        Ok(Self {
            formatter,
            sensitive_keys: options
                .sensitive_keys
                .iter()
                .map(|key| key.to_ascii_lowercase().into_bytes())
                .collect(),
            patterns,
            mask: options.mask.into_bytes(),
            redact_sensitive_parameters: options.redact_sensitive_parameters,
            min_secret_length: options.min_secret_length,
        })
    }

    /// `strtolower($key)` is one of the sensitive keys.
    fn is_sensitive(&self, key: &Key) -> bool {
        match key {
            Key::Str(key) => {
                let key = key.as_bytes().to_ascii_lowercase();
                self.sensitive_keys.contains(&key)
            }
            Key::Int(_) => false,
        }
    }

    /// `redactRecord($record)`: the record with its sensitive keys masked.
    fn redact_record(&self, record: &LogRecord) -> LogRecord {
        let mut record = record.clone();
        record.context = self.redact_keys(&record.context, 0);
        record.extra = self.redact_keys(&record.extra, 0);
        record
    }

    /// `redactKeys($data, $depth)`.
    fn redact_keys(&self, data: &PhpArray, depth: usize) -> PhpArray {
        // context comes from userland and can hold a self-referencing array
        if depth > MAX_DEPTH {
            return data.clone();
        }
        let mut redacted = data.clone();
        for (key, value) in data.iter() {
            if self.is_sensitive(key) {
                redacted.insert(key.clone(), Value::String(self.mask.clone().into()));
            } else if let Value::Array(value) = value {
                redacted.insert(
                    key.clone(),
                    Value::Array(self.redact_keys(value, depth + 1)),
                );
            }
        }
        redacted
    }

    /// `collectSecrets($records)`: the secret values of the records and
    /// their JSON and HTML spellings, longest first.
    fn collect_secrets(&self, records: &[LogRecord]) -> Vec<Vec<u8>> {
        let mut secrets = Vec::new();
        let mut seen = HashSet::new();
        for record in records {
            self.collect(
                &Value::Array(record.context.clone()),
                &mut secrets,
                &mut seen,
                0,
            );
            self.collect(
                &Value::Array(record.extra.clone()),
                &mut secrets,
                &mut seen,
                0,
            );
        }
        if secrets.is_empty() {
            return secrets;
        }

        // every spelling the wrapped formatter can produce has to be looked for: json-escaped with or
        // without unicode/slash escaping, html-escaped, and with line breaks turned into spaces
        let mut escaped_secrets = Vec::new();
        for secret in &secrets {
            let mut spellings = vec![
                utils::htmlspecialchars_noquotes(secret),
                utils::strtr(
                    secret,
                    &[
                        (b"\r\n".to_vec(), b" ".to_vec()),
                        (b"\r".to_vec(), b" ".to_vec()),
                        (b"\n".to_vec(), b" ".to_vec()),
                    ],
                ),
            ];
            let string = Value::String(secret.clone().into());
            let unescaped = JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES;
            for flags in [0, JSON_UNESCAPED_UNICODE, JSON_UNESCAPED_SLASHES, unescaped] {
                let flags = (utils::DEFAULT_JSON_FLAGS & !unescaped) | flags;
                let json = utils::json_encode(&string, Some(flags), true).unwrap_or_default();
                let json = json.as_bytes();
                let json = json.get(1..json.len().saturating_sub(1));
                spellings.push(json.unwrap_or_default().to_vec());
            }
            for escaped in spellings {
                if escaped != *secret && !escaped.is_empty() {
                    escaped_secrets.push(escaped);
                }
            }
        }
        secrets.extend(escaped_secrets);
        let mut unique = Vec::with_capacity(secrets.len());
        for secret in secrets {
            if !unique.contains(&secret) {
                unique.push(secret);
            }
        }
        // longest first, so that overlapping secrets do not leave fragments behind
        unique.sort_by_key(|secret| Reverse(secret.len()));
        unique
    }

    /// `collect($data, $secrets, $seen, $depth)`. `seen` holds the
    /// addresses of the objects visited so far, to survive cyclic graphs.
    fn collect(
        &self,
        data: &Value,
        secrets: &mut Vec<Vec<u8>>,
        seen: &mut HashSet<usize>,
        depth: usize,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        if let Value::Array(data) = data {
            for (key, value) in data.iter() {
                if self.is_sensitive(key) {
                    // the value is masked in the record, but a nested array's leaves can still
                    // leak elsewhere (e.g. json-encoded by PsrLogMessageProcessor)
                    self.collect_sensitive_value(value, secrets, depth + 1);
                    continue;
                }
                self.collect(value, secrets, seen, depth + 1);
            }
            return;
        }

        let Value::Object(object) = data else {
            return;
        };
        if !seen.insert(object_address(&**object)) {
            return;
        }
        // the array walks are essentially free, reflecting on objects is not
        if self.redact_sensitive_parameters {
            for value in utils::sensitive_property_values(&**object) {
                self.add_secret(&value, secrets);
            }
        }

        // formatters normalize an object to its public properties or to jsonSerialize(), so sensitive
        // keys are looked for in both, which also reaches the objects nested inside this one
        let vars = Value::Array(normalizer_formatter::object_vars(&**object));
        self.collect(&vars, secrets, seen, depth);
        // the wrapped formatter deals with jsonSerialize() failing
        if let Some(Ok(serialized)) = object.json_serialize() {
            self.collect(&serialized, secrets, seen, depth);
        }
    }

    /// `collectSensitiveValue($value, $secrets, $depth)`: every string
    /// leaf nested inside a value under a sensitive key.
    fn collect_sensitive_value(&self, value: &Value, secrets: &mut Vec<Vec<u8>>, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        if let Value::Array(values) = value {
            for item in values.values() {
                self.collect_sensitive_value(item, secrets, depth + 1);
            }
            return;
        }
        self.add_secret(value, secrets);
    }

    /// `addSecret($value, $secrets)`: a string (or a `Stringable`'s
    /// string) at least `minSecretLength` bytes long. Numbers are left
    /// out on purpose: sweeping digits out of the output would corrupt
    /// unrelated data.
    fn add_secret(&self, value: &Value, secrets: &mut Vec<Vec<u8>>) {
        let string = match value {
            Value::String(string) => string.clone(),
            // a Stringable secret ends up in the output as its string form, so that is what
            // has to be looked for
            Value::Object(object) if object.is_stringable() => {
                match object.call_method("__toString", &[]) {
                    Some(Ok(Value::String(string))) => string,
                    Some(_) => return,
                    None => match object.to_php_string() {
                        Some(string) => string,
                        None => return,
                    },
                }
            }
            _ => return,
        };
        if !string.is_empty() && string.len() >= self.min_secret_length {
            secrets.push(string.as_bytes().to_vec());
        }
    }

    /// `sweep($formatted, $secrets, $depth)`: removes the secrets and the
    /// patterns from the output, in arrays too (formatters that do not
    /// return a string).
    fn sweep(&self, formatted: Value, secrets: &[Vec<u8>], depth: usize) -> Value {
        if self.patterns.is_empty() && secrets.is_empty() {
            return formatted;
        }

        // deeper than any formatter will render anyway, and a custom one may well
        // hand back a self-referencing array
        if depth > MAX_DEPTH {
            return formatted;
        }

        match formatted {
            Value::String(string) => {
                let mut string = string.as_bytes().to_vec();
                for secret in secrets {
                    string = replace(&string, secret, &self.mask);
                }
                for pattern in &self.patterns {
                    match pattern.replace(&string, &self.mask) {
                        Ok(replaced) => string = replaced,
                        Err(error) => {
                            // the patterns could not be applied so the output cannot be trusted, drop it
                            // entirely. Neither the patterns (which may embed a secret themselves) nor the
                            // mask are reported, preg_last_error_msg() is one of a fixed set of PCRE strings
                            return format!(
                                "[RedactingFormatter dropped this record, pattern redaction failed with \"{}\"]",
                                error.0
                            )
                            .into();
                        }
                    }
                }
                Value::String(PhpString::from(string))
            }
            Value::Array(array) => {
                let mut swept = array.clone();
                for (key, value) in array.iter() {
                    swept.insert(key.clone(), self.sweep(value.clone(), secrets, depth + 1));
                }
                Value::Array(swept)
            }
            other => other,
        }
    }
}

/// The address of an object, its identity (`spl_object_id()`).
fn object_address(object: &dyn PhpObject) -> usize {
    ptr::from_ref(object).cast::<()>().addr()
}

/// `str_replace($search, $replace, $subject)` for one search string.
fn replace(subject: &[u8], search: &[u8], replacement: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(position) = rest
        .windows(search.len())
        .position(|window| window == search)
    {
        out.extend_from_slice(&rest[..position]);
        out.extend_from_slice(replacement);
        rest = &rest[position + search.len()..];
    }
    out.extend_from_slice(rest);
    out
}

impl FormatterInterface for RedactingFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        // secrets must be collected before the keys get masked, as masking loses the values
        let secrets = self.collect_secrets(slice::from_ref(record));
        let formatted = self.formatter.format(&self.redact_record(record))?;
        Ok(self.sweep(formatted, &secrets, 0))
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let secrets = self.collect_secrets(records);
        let records: Vec<LogRecord> = records
            .iter()
            .map(|record| self.redact_record(record))
            .collect();
        let formatted = self.formatter.format_batch(&records)?;
        Ok(self.sweep(formatted, &secrets, 0))
    }

    fn get_wrapped_formatter(&self) -> Option<SharedFormatter> {
        Some(SharedFormatter::clone(&self.formatter))
    }
}
