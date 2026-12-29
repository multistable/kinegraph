// SPDX-License-Identifier: Apache-2.0
//! Labels: names, each with a text for its value, in the form of a run's labels (starts §1), which a start may carry and runs keeps with the run's record, and which a deployment may carry and releases keeps with it (deployments §2): a run's label is runs' word, and a deployment's label releases', and one type states the form of both. It stands in releases' format, the lower of the two, and runs' format exports it again.
//!
//! A label's name is written as a space's name is (principals §1), and its text holds no U+0000 and is held to a value's bound (starts §1, bounds §1): no more than 1,048,576 bytes, counted as JSON writes the text, with its quotes. Nothing else bounds them, neither how many there are nor a length of their own (bounds §4). A [`LabelName`] and [`Labels`] are each made only within those forms, and read only within them, so a body that holds another is refused, as the server refuses it (`malformed`, API §4). The machine never reads a run's label (starts §1), and releases reads no deployment's (deployments §2).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use access::Space;

/// The name of a label, a run's or a deployment's: groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most, as a space's name is written (principals §1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct LabelName(String);

impl LabelName {
    /// Returns the name, as it was read.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_releases::LabelName;
    ///
    /// let name: LabelName = "team-a_2".parse()?;
    /// assert_eq!(name.as_str(), "team-a_2");
    /// assert!("Team".parse::<LabelName>().is_err());
    /// # Ok::<(), kinegraph_releases::NotALabelName>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for LabelName {
    type Err = NotALabelName;

    /// Reads a label's name, and refuses a text that is not written as a space's name is.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.parse::<Space>() {
            Ok(_) => Ok(Self(text.to_owned())),
            Err(_) => Err(NotALabelName),
        }
    }
}

impl<'de> Deserialize<'de> for LabelName {
    /// Reads a label's name as it is written, through [`LabelName::from_str`], so a text that it refuses is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|NotALabelName| D::Error::custom("not a label's name"))
    }
}

impl JsonSchema for LabelName {
    fn schema_name() -> Cow<'static, str> {
        "LabelName".into()
    }

    /// States a label's name as a space's name is stated, by the same pattern and length.
    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut schema = Space::json_schema(generator);
        schema.insert(
            "description".to_owned(),
            "The name of a label, a run's or a deployment's, written as a space's name is (principals §1).".into(),
        );
        schema
    }
}

/// A text that is not a label's name, as starts §1 writes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotALabelName;

/// Labels, a run's or a deployment's: each name with its text, in the order of the names, compared byte by byte (starts §1, deployments §2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Labels(BTreeMap<LabelName, String>);

impl Labels {
    /// The most bytes that a label's text may take, counted as JSON writes the text, with its quotes: a value's bound (bounds §1).
    pub const MOST_TEXT_BYTES: usize = graphs::VALUE_MOST_BYTES;

    /// Returns the labels of `labels`, or none where a text holds U+0000 or is past [`Labels::MOST_TEXT_BYTES`].
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::BTreeMap;
    ///
    /// use kinegraph_releases::Labels;
    ///
    /// let labels = Labels::new(BTreeMap::from([("team".parse()?, "billing".to_owned())]));
    /// assert_eq!(labels.map(|labels| labels.as_map().len()), Some(1));
    /// assert_eq!(Labels::new(BTreeMap::from([("team".parse()?, "a\0b".to_owned())])), None);
    /// # Ok::<(), kinegraph_releases::NotALabelName>(())
    /// ```
    #[must_use]
    pub fn new(labels: BTreeMap<LabelName, String>) -> Option<Self> {
        labels
            .values()
            .all(|text| !text.contains('\0') && within(text))
            .then_some(Self(labels))
    }

    /// Returns each name with its text, in the order of the names.
    #[must_use]
    pub fn as_map(&self) -> &BTreeMap<LabelName, String> {
        &self.0
    }

    /// Returns whether there is no label.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Returns whether `text`, written as JSON with its quotes, takes [`Labels::MOST_TEXT_BYTES`] at most.
fn within(text: &str) -> bool {
    serde_json::to_string(text).is_ok_and(|written| written.len() <= Labels::MOST_TEXT_BYTES)
}

impl<'de> Deserialize<'de> for Labels {
    /// Reads labels as an object of names with their texts, and refuses a name that is not a label's, a name named twice, or a text that holds U+0000 or is past a value's bound.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(deserializer.deserialize_map(EachNamedOnce)?)
            .ok_or_else(|| D::Error::custom("a label's text with U+0000 or past a value's bound"))
    }
}

/// What reads labels' names with their texts, and refuses a name named twice.
struct EachNamedOnce;

impl<'de> Visitor<'de> for EachNamedOnce {
    type Value = BTreeMap<LabelName, String>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object of label names, each with a text")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut labels = BTreeMap::new();
        while let Some((name, text)) = map.next_entry::<LabelName, String>()? {
            if labels.insert(name, text).is_some() {
                return Err(A::Error::custom("a label named twice"));
            }
        }
        Ok(labels)
    }
}

impl JsonSchema for Labels {
    fn schema_name() -> Cow<'static, str> {
        "Labels".into()
    }

    /// States labels as an object of label names, each with a label's text.
    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "description": "Labels, a run's (starts §1) or a deployment's (deployments §2): each name with its text.",
            "propertyNames": generator.subschema_for::<LabelName>(),
            "additionalProperties": generator.subschema_for::<LabelText>(),
        })
    }
}

/// A label's text, as the schema states it. No value is of this type, which only gives the schema its definition: [`Labels`] holds each text, and [`Labels::new`] judges it.
enum LabelText {}

impl JsonSchema for LabelText {
    fn schema_name() -> Cow<'static, str> {
        "LabelText".into()
    }

    /// States a label's text as a text that holds no U+0000. Its bound, counted in bytes, is said and not stated, since a schema counts characters.
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "The text of a label, a run's or a deployment's: it holds no U+0000 (starts §1), and takes 1,048,576 bytes at most, written as JSON with its quotes, which is a value's bound (bounds §1).",
            "pattern": r"^[^\x00]*$",
        })
    }
}
