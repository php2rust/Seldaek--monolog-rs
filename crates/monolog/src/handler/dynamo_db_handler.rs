//! `DynamoDbHandler`: puts each record as an item into a `DynamoDB`
//! table.
//!
//! PHP takes aws-sdk-php's `DynamoDbClient` and marshals the formatted
//! record with its `Marshaler`. Here the client is the
//! [`DynamoDbClient`] trait and the item is made of [`AttributeValue`]s,
//! marshaled as aws-sdk-php does. With the `dynamodb` feature,
//! [`AwsDynamoDbClient`] puts the item with the `aws-sdk-dynamodb`
//! crate.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/DynamoDbHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::formatter::ScalarFormatter;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// A `DynamoDB` attribute value, as aws-sdk-php's `Marshaler` writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValue {
    /// `['S' => $string]`.
    S(Vec<u8>),
    /// `['N' => (string) $number]`.
    N(String),
    /// `['BOOL' => $bool]`.
    Bool(bool),
    /// `['NULL' => true]`.
    Null,
    /// `['L' => [...]]`: a list.
    L(Vec<Self>),
    /// `['M' => [...]]`: a map, in the array's order.
    M(Vec<(String, Self)>),
}

/// An item: attribute names and values, in the array's order.
pub type Item = Vec<(String, AttributeValue)>;

/// aws-sdk-php's `DynamoDbClient`: `putItem()`.
pub trait DynamoDbClient: Send + Sync {
    /// `putItem(['TableName' => $table, 'Item' => $item])`.
    fn put_item(&self, table: &str, item: Item) -> Result<(), Thrown>;
}

/// The `Marshaler`'s failure for a value it cannot write.
fn unsupported() -> Thrown {
    Thrown::new(
        "UnexpectedValueException",
        "The type of the provided value is not supported.",
        0,
    )
}

/// `Marshaler::marshalValue($value)`.
pub fn marshal_value(value: &Value) -> Result<AttributeValue, Thrown> {
    Ok(match value {
        Value::String(s) => AttributeValue::S(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) => AttributeValue::N(
            String::from_utf8_lossy(ops::to_string(value)?.as_bytes()).into_owned(),
        ),
        Value::Bool(b) => AttributeValue::Bool(*b),
        Value::Null => AttributeValue::Null,
        Value::Array(array) => marshal_array(array)?,
        Value::Object(object) => {
            if let Some(serialized) = object.json_serialize() {
                return marshal_value(&serialized?);
            }
            AttributeValue::M(marshal_item(&object.properties())?)
        }
        Value::Resource(_) => return Err(unsupported()),
    })
}

/// A list (keys 0, 1, ...) as `L`, any other array as `M`.
fn marshal_array(array: &PhpArray) -> Result<AttributeValue, Thrown> {
    if array.is_list() {
        return Ok(AttributeValue::L(
            array
                .values()
                .map(marshal_value)
                .collect::<Result<_, _>>()?,
        ));
    }
    Ok(AttributeValue::M(marshal_item(array)?))
}

/// `Marshaler::marshalItem($item)`.
pub fn marshal_item(item: &PhpArray) -> Result<Item, Thrown> {
    let mut marshaled = Vec::with_capacity(item.len());
    for (key, value) in item.iter() {
        let name = match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        };
        marshaled.push((name, marshal_value(value)?));
    }
    Ok(marshaled)
}

/// `DynamoDbHandler`: puts each record as an item into a `DynamoDB` table.
pub struct DynamoDbHandler {
    base: AbstractHandler,
    client: Box<dyn DynamoDbClient>,
    table: String,
}

impl fmt::Debug for DynamoDbHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DynamoDbHandler")
            .field("base", &self.base)
            .field("table", &self.table)
            .finish_non_exhaustive()
    }
}

impl DynamoDbHandler {
    /// `DATE_FORMAT`.
    pub const DATE_FORMAT: &str = "Y-m-d\\TH:i:s.uO";

    /// `new DynamoDbHandler($client, $table, $level, $bubble)`.
    pub fn new(
        client: Box<dyn DynamoDbClient>,
        table: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            client,
            table: table.to_owned(),
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `filterEmptyFields($record)`: without the empty arrays.
    fn filter_empty_fields(record: &PhpArray) -> PhpArray {
        let mut filtered = PhpArray::new();
        for (key, value) in record.iter() {
            if !matches!(value, Value::Array(array) if array.is_empty()) {
                filtered.insert(key.clone(), value.clone());
            }
        }
        filtered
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

impl AbstractProcessingHandler for DynamoDbHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        let mut formatter = ScalarFormatter::default();
        formatter
            .normalizer_mut()
            .set_date_format(Self::DATE_FORMAT);
        Ok(shared(formatter))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let Value::Array(formatted) = &record.formatted else {
            return Err(Thrown::new(
                "TypeError",
                "Monolog\\Handler\\DynamoDbHandler::filterEmptyFields(): Argument #1 ($record) must be of type array",
                0,
            ));
        };
        let filtered = Self::filter_empty_fields(formatted);
        let item = marshal_item(&filtered)?;
        self.client.put_item(&self.table, item)
    }
}

processing_handler!(DynamoDbHandler, reset = reset_handler);

#[cfg(feature = "dynamodb")]
pub use self::aws::AwsDynamoDbClient;

/// The `aws-sdk-dynamodb` client.
#[cfg(feature = "dynamodb")]
mod aws {
    use std::collections::HashMap;

    use aws_sdk_dynamodb::Client;
    use aws_sdk_dynamodb::primitives::Blob;
    use aws_sdk_dynamodb::types::AttributeValue as AwsValue;
    use php2rs_compatibility_tools::value::Thrown;
    use tokio::runtime::{Builder, Runtime};

    use super::{AttributeValue, DynamoDbClient, Item};

    /// An `aws-sdk-dynamodb` client, with the runtime that runs its
    /// requests.
    #[derive(Debug)]
    pub struct AwsDynamoDbClient {
        client: Client,
        runtime: Runtime,
    }

    impl AwsDynamoDbClient {
        /// A client that sends its requests on a runtime of its own.
        pub fn new(client: Client) -> Result<Self, Thrown> {
            let runtime = Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))?;
            Ok(Self { client, runtime })
        }
    }

    /// An attribute value of the AWS crate. A string that is not UTF-8
    /// is a binary value.
    fn aws_value(value: AttributeValue) -> AwsValue {
        match value {
            AttributeValue::S(s) => match String::from_utf8(s) {
                Ok(s) => AwsValue::S(s),
                Err(error) => AwsValue::B(Blob::new(error.into_bytes())),
            },
            AttributeValue::N(n) => AwsValue::N(n),
            AttributeValue::Bool(b) => AwsValue::Bool(b),
            AttributeValue::Null => AwsValue::Null(true),
            AttributeValue::L(list) => AwsValue::L(list.into_iter().map(aws_value).collect()),
            AttributeValue::M(map) => AwsValue::M(aws_item(map)),
        }
    }

    fn aws_item(item: Item) -> HashMap<String, AwsValue> {
        item.into_iter()
            .map(|(name, value)| (name, aws_value(value)))
            .collect()
    }

    impl DynamoDbClient for AwsDynamoDbClient {
        fn put_item(&self, table: &str, item: Item) -> Result<(), Thrown> {
            self.runtime
                .block_on(
                    self.client
                        .put_item()
                        .table_name(table)
                        .set_item(Some(aws_item(item)))
                        .send(),
                )
                .map(|_| ())
                .map_err(|error| {
                    Thrown::new(
                        "Aws\\DynamoDb\\Exception\\DynamoDbException",
                        error.to_string(),
                        0,
                    )
                })
        }
    }
}
