// SPDX-License-Identifier: Apache-2.0
//! A value as it crosses Temporal, in the types of Temporal's library (Temporal runner §10): one payload of a raw value, whose metadata's `encoding` names how its data is written, and which [`Encoded`] holds as the runner's own plain value.

use std::collections::HashMap;

use serde_json::Value;
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::Payload;

use crate::{Encoded, Unread, encoded, one_value};

/// The key of a payload's metadata that names its encoding.
const ENCODING: &str = "encoding";

/// Returns `encoded` as one payload of Temporal's.
pub(crate) fn payload(encoded: Encoded) -> Payload {
    Payload {
        metadata: HashMap::from([(ENCODING.to_owned(), encoded.encoding)]),
        data: encoded.data,
        ..Payload::default()
    }
}

/// Returns what `payload` holds, as the runner's own plain value: the bytes of its metadata's `encoding`, empty where it names none, and its data.
pub(crate) fn encoded_of(payload: &Payload) -> Encoded {
    Encoded {
        encoding: payload.metadata.get(ENCODING).cloned().unwrap_or_default(),
        data: payload.data.clone(),
    }
}

/// Returns `value` as Temporal takes one value: its canonical form, encoded as plain JSON, as one payload.
///
/// # Errors
///
/// [`canonical::Unwritten`] where `value` holds a number that no finite double holds.
pub(crate) fn raw(value: &Value) -> Result<RawValue, canonical::Unwritten> {
    Ok(RawValue::new(vec![payload(encoded(value)?)]))
}

/// Returns each payload that `raw` holds, as the runner's own plain value.
pub(crate) fn encoded_all(raw: &RawValue) -> Vec<Encoded> {
    raw.payloads.iter().map(encoded_of).collect()
}

/// Returns the one value that `raw` holds, as [`one_value`] reads it.
///
/// # Errors
///
/// What [`one_value`] refuses of its payloads.
pub(crate) fn read(raw: &RawValue) -> Result<Value, Unread> {
    one_value(&encoded_all(raw))
}
