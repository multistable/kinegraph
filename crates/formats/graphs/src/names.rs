// SPDX-License-Identifier: Apache-2.0
//! Graphs' own names, which its published language writes: a workflow's name, a name in a document, a kind and its version, a kind's name, the name of a trigger's kind, an error type and a kind's version, each with the form that its page gives it. A document writes a connection's name too, which is access's (`access::ConnectionName`).
//!
//! A name is compared exactly as it is written, so its form is all that a schema can say of it. [`Name`], [`KindName`], [`KindVersion`] and [`ErrorType`] are read back as they are written, judging nothing, as their constructors judge nothing. A [`WorkflowName`] is made by [`WorkflowName::written`] alone, so whatever holds one holds a name that document §1 admits. A [`WorkflowName`] and a [`KindAndVersion`] are each read back only through its `written`, so a text that it does not take is refused. A text whose form is yet to be judged is given to `written`, of a [`WorkflowName`], a [`Name`], a [`KindName`], a [`KindVersion`], a [`KindAndVersion`] or an [`ErrorType`]: each gives the name only where the text has the form that the type's schema states, so the form is judged in one place, here, for whoever reads such a text. In every form a letter is one of ASCII's and a digit one of its ten (foundations §5): each pattern says so, and no judge takes another. [`is_namespace`] judges a namespace of kinds alone, the form that a kind's name opens with and that each part of an error type has, and [`NAMESPACE_OF_KINDS`] says it for a refusal. Whether the name names something that is there, such as a node that an edge leaves, is the check's.

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

/// A workflow's name in its space: groups of lower-case letters and digits, joined by single hyphens, 63 characters at most (document §1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
pub struct WorkflowName(
    #[schemars(pattern(WorkflowName::PATTERN), length(max = WorkflowName::LONGEST))] String,
);

impl WorkflowName {
    /// The most characters that a workflow's name holds.
    pub const LONGEST: usize = 63;

    /// The pattern that the schema states for a workflow's name, beside its length, and that a leaf's description states of a word that opens with one, such as a revision (command line §8). [`WorkflowName::written`] reads the same form, and holds it to [`WorkflowName::LONGEST`], which the pattern cannot say.
    pub const PATTERN: &str = r"^[a-z0-9]+(-[a-z0-9]+)*$";

    /// How a workflow's name is written, as a refusal says it (document §1): the form that [`WorkflowName::written`] reads.
    pub const FORM: &str =
        "groups of lower-case letters and digits, joined by single hyphens, 63 characters at most";

    /// Returns the workflow's name that `text` writes, or none where `text` is not written as a workflow's name is: groups of lower-case letters and digits, joined by single hyphens, 63 characters at most (document §1).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::WorkflowName;
    ///
    /// assert_eq!(WorkflowName::written("refund-2").as_ref().map(WorkflowName::as_str), Some("refund-2"));
    /// assert_eq!(WorkflowName::written("refund--2"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        let group = |group: &str| {
            !group.is_empty()
                && (group.chars())
                    .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
        };
        // Every character of the form is one byte, so a text of the form has as many bytes as characters.
        (text.len() <= Self::LONGEST && text.split('-').all(group)).then(|| Self(text.to_owned()))
    }

    /// Returns the name, as it was read.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::WorkflowName;
    ///
    /// let name = WorkflowName::written("refund-2").ok_or("no workflow's name")?;
    /// assert_eq!(name.as_str(), "refund-2");
    /// # Ok::<(), &str>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for WorkflowName {
    /// Reads a workflow's name through [`WorkflowName::written`], so a text that it does not take is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::written(&text).ok_or_else(|| D::Error::custom("not a workflow's name"))
    }
}

/// A name in a document: 1 to 63 of letters, digits, `_` and `-`, as a node's id is written (document §2). A port, a message edge and a receive are named so too.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct Name(#[schemars(pattern(format!("^[A-Za-z0-9_-]{{1,{}}}$", Name::LONGEST)))] pub String);

impl Name {
    /// The most characters that a name in a document holds.
    pub const LONGEST: usize = 63;

    /// Returns the name that `text` writes, or none where `text` is not written as a name in a document is: 1 to 63 of letters, digits, `_` and `-` (document §2).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Name;
    ///
    /// assert_eq!(Name::written("fetch_order"), Some(Name("fetch_order".to_owned())));
    /// assert_eq!(Name::written("fetch.order"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        of(text, Self::LONGEST, "_-").then(|| Self(text.to_owned()))
    }

    /// Returns the port `main`, on which a node emits what its work gives: the one port that an effect states, and the port of a trigger, a transform, a wait and a collect (manifest §3, document §5, kinds §2 to §4).
    #[must_use]
    pub fn main() -> Self {
        Self("main".to_owned())
    }

    /// Returns the port `error`, which every node that settles once has and on which nothing is emitted: an edge that leaves it reads the firing that failed (foundations §2.3, manifest §3).
    #[must_use]
    pub fn error() -> Self {
        Self("error".to_owned())
    }
}

/// A kind and its version, written `name@version` (document §2). A name with a namespace opens with it and a dot; a name with no namespace is one of kinegraph's own and has no dot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct KindAndVersion(
    #[schemars(pattern(
        r"^([a-z][a-z0-9_]*\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})@[A-Za-z0-9_.-]{1,64}$"
    ))]
    pub String,
);

impl<'de> Deserialize<'de> for KindAndVersion {
    /// Reads a kind and its version through [`KindAndVersion::written`], so a text that it does not take is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::written(&text).ok_or_else(|| D::Error::custom("not a kind and its version"))
    }
}

/// A kind's name, as a document writes it before the `@` (manifest §1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct KindName(
    #[schemars(pattern(r"^([a-z][a-z0-9_]*\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})$"))]
    pub  String,
);

impl KindAndVersion {
    /// Returns the kind and version that `text` writes, or none where `text` is not written `name@version`: a kind's name as [`KindName::written`] takes it, an `@`, and a version as [`KindVersion::written`] takes it (document §2).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{KindAndVersion, KindName};
    ///
    /// let written = KindAndVersion::written("shop.refund@1");
    /// assert_eq!(written.map(|both| both.kind()), Some(KindName("shop.refund".to_owned())));
    /// assert_eq!(KindAndVersion::written("shop.refund"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        let (kind, version) = text.split_once('@')?;
        (KindName::written(kind).is_some() && KindVersion::written(version).is_some())
            .then(|| Self(text.to_owned()))
    }

    /// Returns `kind` and `version` joined as a document writes them, `name@version` (document §2).
    #[must_use]
    pub fn of(kind: &KindName, version: &KindVersion) -> Self {
        Self(format!("{}@{}", kind.0, version.0))
    }

    /// Returns the kind's name, reading the text as one written `name@version`: what stands before its first `@`. One read, or made by [`KindAndVersion::written`], holds an `@`; one made by its constructor is not judged, so of a text that holds no `@` it gives the whole text.
    #[must_use]
    pub fn kind(&self) -> KindName {
        let kind = self
            .0
            .split_once('@')
            .map_or(self.0.as_str(), |(kind, _)| kind);
        KindName(kind.to_owned())
    }

    /// Returns the kind's version, reading the text as one written `name@version`: what stands after its first `@`. One read, or made by [`KindAndVersion::written`], holds an `@`; one made by its constructor is not judged, so of a text that holds no `@` it gives an empty version.
    #[must_use]
    pub fn version(&self) -> KindVersion {
        let version = self.0.split_once('@').map_or("", |(_, version)| version);
        KindVersion(version.to_owned())
    }
}

impl KindName {
    /// Returns the kind's name that `text` writes, or none where `text` is not written as a kind's name is: a namespace, a dot, and then 1 to 128 of letters, digits, `_`, `.` and `-`; or, with no namespace, 1 to 128 of letters, digits, `_` and `-` (manifest §1). A namespace is a lower-case letter and then lower-case letters, digits and `_`.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::KindName;
    ///
    /// assert_eq!(KindName::written("shop.refund"), Some(KindName("shop.refund".to_owned())));
    /// assert_eq!(KindName::written("Shop.refund"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        let named = match text.split_once('.') {
            Some((namespace, rest)) => is_namespace(namespace) && of(rest, 128, "_.-"),
            None => of(text, 128, "_-"),
        };
        named.then(|| Self(text.to_owned()))
    }

    /// Returns the kind's namespace, which is what stands before its first dot, or none for one of kinegraph's own (manifest §1).
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.0.split_once('.').map(|(namespace, _)| namespace)
    }

    /// Returns whether the kind is one of kinegraph's own: a name with no namespace (manifest §1).
    #[must_use]
    pub fn is_own(&self) -> bool {
        self.namespace().is_none()
    }
}

/// The name of a kind that is not kinegraph's own, which has a namespace: the name of a trigger's kind (providers §2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TriggerKindName(
    #[schemars(pattern(r"^[a-z][a-z0-9_]*\.[A-Za-z0-9_.-]{1,128}$"))] pub String,
);

/// An error type: two or more parts joined by dots, each a lower-case letter and then lower-case letters, digits and `_` (errors §2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct ErrorType(#[schemars(pattern(r"^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$"))] pub String);

impl ErrorType {
    /// Returns the error type that `text` writes, or none where `text` is not written as an error type is: two or more parts joined by dots, each a lower-case letter and then lower-case letters, digits and `_` (errors §2).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::ErrorType;
    ///
    /// assert_eq!(ErrorType::written("shop.busy"), Some(ErrorType("shop.busy".to_owned())));
    /// assert_eq!(ErrorType::written("busy"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        (text.contains('.') && text.split('.').all(is_namespace)).then(|| Self(text.to_owned()))
    }

    /// Returns whether the error type opens with `namespace`, as a kind's own error type opens with the kind's (errors §2): its first part is that namespace. A text of one part, which is no error type's form, opens with none.
    #[must_use]
    pub fn opens_with(&self, namespace: &str) -> bool {
        (self.0.split_once('.')).is_some_and(|(first, _)| first == namespace)
    }
}

/// A kind's version, as a document writes it after the `@`: 1 to 64 of letters, digits, `_`, `.` and `-` (document §2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct KindVersion(#[schemars(pattern(r"^[A-Za-z0-9_.-]{1,64}$"))] pub String);

impl KindVersion {
    /// Returns the kind's version that `text` writes, or none where `text` is not written as a version is: 1 to 64 of letters, digits, `_`, `.` and `-` (document §2).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::KindVersion;
    ///
    /// assert_eq!(KindVersion::written("1"), Some(KindVersion("1".to_owned())));
    /// assert_eq!(KindVersion::written(""), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        of(text, 64, "_.-").then(|| Self(text.to_owned()))
    }
}

/// Returns whether `text` is 1 to `most` characters, each a letter, a digit or one of `beside`.
fn of(text: &str, most: usize, beside: &str) -> bool {
    (1..=most).contains(&text.chars().count())
        && (text.chars())
            .all(|character| character.is_ascii_alphanumeric() || beside.contains(character))
}

/// How a namespace of kinds is written, as a refusal says it (document §2): the form that [`is_namespace`] takes.
pub const NAMESPACE_OF_KINDS: &str =
    "a namespace of kinds: a lower-case letter, then lower-case letters, digits and `_`";

/// Returns whether `text` is written as a namespace of kinds is: a lower-case letter and then lower-case letters, digits and `_` (document §2). A kind's name opens with its namespace and a dot ([`KindName::written`]), and each part of an error type has the same form ([`ErrorType::written`]), so the form is judged here alone.
///
/// # Examples
///
/// ```
/// use kinegraph_graphs::is_namespace;
///
/// assert!(is_namespace("shop_2"));
/// assert!(!is_namespace("Shop"));
/// assert!(!is_namespace("shop.refund"));
/// ```
#[must_use]
pub fn is_namespace(text: &str) -> bool {
    let mut characters = text.chars();
    (characters.next()).is_some_and(|first| first.is_ascii_lowercase())
        && characters.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}
