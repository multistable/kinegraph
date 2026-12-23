// SPDX-License-Identifier: Apache-2.0
//! The rules: the name of what the check found, one of a fixed list, which a finding writes as its `rule` (types §3).
//!
//! Each rule has a title, which says what was found, and a fix, which says how it is mended, each the same every time, and stands in `rule/texts.rs`; and an example, `rules/<rule>.json` in this crate: what the check is given, as the texts of its files, and every finding that the check makes of it, in the check's order. A rule is added by a member of [`Rule`], its place in [`Rule::ALL`], an arm in each `match` here and in `rule/texts.rs`, which the compiler asks for, and its example.

mod texts;

use serde::Serialize;

/// A rule's name, as a finding's schema states its form: lower-case words joined by `_`.
pub(crate) const RULE_PATTERN: &str = "^[a-z]+(_[a-z]+)*$";

/// The name of what the check found, one of a fixed list. Each is described by its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// The file is not JSON, or holds no value.
    NotJson,
    /// A `\u` escape in the file writes half of a surrogate pair alone, which no Unicode text can hold.
    NotUnicode,
    /// A number, a length, a depth or a count is outside the bounds that its page states.
    OutOfBounds,
    /// The file states a version of its format other than 1, the one version that the format has.
    WrongFormatVersion,
    /// The file states twice what it may state once.
    StatedTwice,
    /// An object holds a field that it does not take where it stands.
    FieldNotTaken,
    /// An object does not state a field that it must state.
    FieldNotStated,
    /// An object states both of two fields, of which it takes one.
    BothStated,
    /// A value is not of the form that its place takes.
    WrongForm,
    /// A word is not one of those that its place takes.
    NotOneOf,
    /// A name is not written in its form.
    NotAName,
    /// The text of an expression, of a path or of a pattern does not parse.
    NotParsed,
    /// An expression writes what no expression may: a function, a name that it may not call, `??` or `?:`, or `$toMillis` otherwise than as the document page states.
    ExpressionNotAllowed,
    /// An expression stands where only a literal may.
    ExpressionNotTaken,
    /// A literal text is a path from a source, where an expression may stand, and a text is never read as an expression.
    PathAsText,
    /// A read names no source.
    NoSource,
    /// A read names a source or a port that its reader may not read where it stands.
    ReadNotAllowed,
    /// A read names a node from which no path of edges leads to its reader.
    NotAnAncestor,
    /// The file names a node, a port, a field or a kind that is not there.
    UnknownReference,
    /// The lock file holds no manifest of a kind with a namespace that the document names.
    NoManifest,
    /// The lock file holds a manifest of one of kinegraph's own kinds, whose manifest the check carries.
    OwnKindManifest,
    /// The edges make a cycle, and a graph has none.
    Cycle,
    /// The document holds no trigger, and a run starts from one.
    NoTrigger,
    /// An edge enters a node that takes no in-edge.
    InEdgeNotTaken,
    /// No edge enters a node that takes one.
    NoInEdge,
    /// No edge leaves a port that must have an out-edge, as each port that a switch's case or default names must.
    NoOutEdge,
    /// An edge leaves the port `error` of a node that does not say `on_error: continue`.
    ErrorEdgeWithoutContinue,
    /// A port is named `error` or `failed`, a name that the node's shape gives a port of its own.
    PortReserved,
    /// A failure's error type is one that the engine makes, or does not open with its kind's namespace.
    ErrorTypeNotOwn,
    /// The check cannot read a schema.
    SchemaUnread,
    /// A schema can be read, and is not of the form that its place takes.
    SchemaNotTaken,
    /// A value does not pass the schema that it is held to.
    DoesNotPass,
    /// This build does not check what stands here, and says nothing of whether it is right.
    NotChecked,
}

impl Rule {
    /// Every rule, in the order of the list that is generated for every client.
    pub const ALL: [Self; 33] = [
        Self::NotJson,
        Self::NotUnicode,
        Self::OutOfBounds,
        Self::WrongFormatVersion,
        Self::StatedTwice,
        Self::FieldNotTaken,
        Self::FieldNotStated,
        Self::BothStated,
        Self::WrongForm,
        Self::NotOneOf,
        Self::NotAName,
        Self::NotParsed,
        Self::ExpressionNotAllowed,
        Self::ExpressionNotTaken,
        Self::PathAsText,
        Self::NoSource,
        Self::ReadNotAllowed,
        Self::NotAnAncestor,
        Self::UnknownReference,
        Self::NoManifest,
        Self::OwnKindManifest,
        Self::Cycle,
        Self::NoTrigger,
        Self::InEdgeNotTaken,
        Self::NoInEdge,
        Self::NoOutEdge,
        Self::ErrorEdgeWithoutContinue,
        Self::PortReserved,
        Self::ErrorTypeNotOwn,
        Self::SchemaUnread,
        Self::SchemaNotTaken,
        Self::DoesNotPass,
        Self::NotChecked,
    ];

    /// Returns the rule's name, as a finding writes it.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Rule;
    ///
    /// assert_eq!(Rule::OutOfBounds.name(), "out_of_bounds");
    /// assert_eq!(Rule::named("not_json"), Some(Rule::NotJson));
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NotJson => "not_json",
            Self::NotUnicode => "not_unicode",
            Self::OutOfBounds => "out_of_bounds",
            Self::WrongFormatVersion => "wrong_format_version",
            Self::StatedTwice => "stated_twice",
            Self::FieldNotTaken => "field_not_taken",
            Self::FieldNotStated => "field_not_stated",
            Self::BothStated => "both_stated",
            Self::WrongForm => "wrong_form",
            Self::NotOneOf => "not_one_of",
            Self::NotAName => "not_a_name",
            Self::NotParsed => "not_parsed",
            Self::ExpressionNotAllowed => "expression_not_allowed",
            Self::ExpressionNotTaken => "expression_not_taken",
            Self::PathAsText => "path_as_text",
            Self::NoSource => "no_source",
            Self::ReadNotAllowed => "read_not_allowed",
            Self::NotAnAncestor => "not_an_ancestor",
            Self::UnknownReference => "unknown_reference",
            Self::NoManifest => "no_manifest",
            Self::OwnKindManifest => "own_kind_manifest",
            Self::Cycle => "cycle",
            Self::NoTrigger => "no_trigger",
            Self::InEdgeNotTaken => "in_edge_not_taken",
            Self::NoInEdge => "no_in_edge",
            Self::NoOutEdge => "no_out_edge",
            Self::ErrorEdgeWithoutContinue => "error_edge_without_continue",
            Self::PortReserved => "port_reserved",
            Self::ErrorTypeNotOwn => "error_type_not_own",
            Self::SchemaUnread => "schema_unread",
            Self::SchemaNotTaken => "schema_not_taken",
            Self::DoesNotPass => "does_not_pass",
            Self::NotChecked => "not_checked",
        }
    }

    /// Returns the rule that has the name, or none where no rule has it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|rule| rule.name() == name)
    }
}
