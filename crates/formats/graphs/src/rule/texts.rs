// SPDX-License-Identifier: Apache-2.0
//! The two sentences of each rule, its title, which says what was found, and its fix, which says how it is mended; and its example, what the check is given and what it finds.
//!
//! The sentences are the same each time that a rule is found, so a client never reads them to learn what is wrong at a place: that is the finding's `message`. A title speaks of the file, and a fix names no value of a document: where it points, it points at what the finding says.

use crate::Rule;

impl Rule {
    /// Returns the rule's title: one sentence that says what was found.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::NotJson => "The file is not JSON, or holds no value.",
            Self::NotUnicode => {
                "A `\\u` escape in the file writes half of a surrogate pair alone, which no Unicode text can hold."
            }
            Self::OutOfBounds => {
                "A number, a length, a depth or a count is outside the bounds that its page states."
            }
            Self::WrongFormatVersion => {
                "The file states a version of its format other than 1, the one version that the format has."
            }
            Self::StatedTwice => "The file states twice what it may state once.",
            Self::FieldNotTaken => "An object holds a field that it does not take where it stands.",
            Self::FieldNotStated => "An object does not state a field that it must state.",
            Self::BothStated => "An object states both of two fields, of which it takes one.",
            Self::WrongForm => "A value is not of the form that its place takes.",
            Self::NotOneOf => "A word is not one of those that its place takes.",
            Self::NotAName => "A name is not written in its form.",
            Self::NotParsed => {
                "The text of an expression, of a path or of a pattern does not parse."
            }
            Self::ExpressionNotAllowed => {
                "An expression writes what no expression may: a function, a name that it may not call, `??` or `?:`, or `$toMillis` otherwise than as the document page states."
            }
            Self::ExpressionNotTaken => "An expression stands where only a literal may.",
            Self::PathAsText => {
                "A literal text is a path from a source, where an expression may stand, and a text is never read as an expression."
            }
            Self::NoSource => "A read names no source.",
            Self::ReadNotAllowed => {
                "A read names a source or a port that its reader may not read where it stands."
            }
            Self::NotAnAncestor => {
                "A read names a node from which no path of edges leads to its reader."
            }
            Self::UnknownReference => {
                "The file names a node, a port, a field or a kind that is not there."
            }
            Self::NoManifest => {
                "The lock file holds no manifest of a kind with a namespace that the document names."
            }
            Self::OwnKindManifest => {
                "The lock file holds a manifest of one of kinegraph's own kinds, whose manifest the check carries."
            }
            Self::Cycle => "The edges make a cycle, and a graph has none.",
            Self::NoTrigger => "The document holds no trigger, and a run starts from one.",
            Self::InEdgeNotTaken => "An edge enters a node that takes no in-edge.",
            Self::NoInEdge => "No edge enters a node that takes one.",
            Self::NoOutEdge => {
                "No edge leaves a port that must have an out-edge, as each port that a switch's case or default names must."
            }
            Self::ErrorEdgeWithoutContinue => {
                "An edge leaves the port `error` of a node that does not say `on_error: continue`."
            }
            Self::PortReserved => {
                "A port is named `error` or `failed`, a name that the node's shape gives a port of its own."
            }
            Self::ErrorTypeNotOwn => {
                "A failure's error type is one that the engine makes, or does not open with its kind's namespace."
            }
            Self::SchemaUnread => "The check cannot read a schema.",
            Self::SchemaNotTaken => {
                "A schema can be read, and is not of the form that its place takes."
            }
            Self::DoesNotPass => "A value does not pass the schema that it is held to.",
            Self::NotChecked => {
                "This build does not check what stands here, and says nothing of whether it is right."
            }
        }
    }

    /// Returns the rule's fix: one sentence that says how what was found is mended.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each rule, which the compiler asks for, so the match grows with the list of rules"
    )]
    pub const fn fix(self) -> &'static str {
        match self {
            Self::NotJson => {
                "Write the file as JSON, mending what the finding's message says is wrong."
            }
            Self::NotUnicode => {
                "Write both halves of the pair, one after the other, or the character itself."
            }
            Self::OutOfBounds => {
                "Bring the value within the bounds that the page of the file's format states for its place."
            }
            Self::WrongFormatVersion => {
                "Write the format's version as 1, and the rest of the file in the form that version 1 gives it."
            }
            Self::StatedTwice => {
                "Keep one of the two, or tell them apart where both are meant, and mend what names the one that changes."
            }
            Self::FieldNotTaken => {
                "Take the field out, or write it where the page of the file's format takes it, by the name that the page gives it."
            }
            Self::FieldNotStated => {
                "State the field that the finding names, in the form that the page of the file's format gives it."
            }
            Self::BothStated => "Keep the field that is meant, and take the other out.",
            Self::WrongForm => {
                "Write the value in the form that the page of the file's format gives its place."
            }
            Self::NotOneOf => "Write one of the words that the finding lists.",
            Self::NotAName => {
                "Write the name in the form that the page of the file's format gives it, and mend what names it."
            }
            Self::NotParsed => {
                "Write the text in its language's grammar, mended where the finding says that it stops."
            }
            Self::ExpressionNotAllowed => {
                "Write the expression without it, in the form that the document page gives in its place."
            }
            Self::ExpressionNotTaken => "Write a literal in its place.",
            Self::PathAsText => {
                "Write the path as an expression: an object whose one key, `$expr`, holds the path without its opening `$.`."
            }
            Self::NoSource => {
                "Start the read at the key of a source, as the document page names the sources."
            }
            Self::ReadNotAllowed => {
                "Read only what the document page lets this reader read where it stands."
            }
            Self::NotAnAncestor => {
                "Read a node from which a path of edges leads to the reader, or lead such a path from the node that is read."
            }
            Self::UnknownReference => "Name one that is there, or state the one that is named.",
            Self::NoManifest => {
                "Add the kind's manifest to the lock file and check again: its worker's program gives it when started with `--manifests`, and a provider's kind has its from the provider's catalogue, as the manifest page says."
            }
            Self::OwnKindManifest => "Take the manifest out of the lock file.",
            Self::Cycle => {
                "Take out an edge of the cycle, or lead it to a node from which no path comes back."
            }
            Self::NoTrigger => {
                "Add a trigger, and lead an edge from it to the node where a run begins."
            }
            Self::InEdgeNotTaken => "Lead the edge to another node, or take it out.",
            Self::NoInEdge => "Lead an edge to the node from one before it, or take the node out.",
            Self::NoOutEdge => "Lead an edge from the port, or take out what names the port.",
            Self::ErrorEdgeWithoutContinue => {
                "Say `\"on_error\": \"continue\"` on the node that the edge leaves, or take the edge out."
            }
            Self::PortReserved => "Give the port another name.",
            Self::ErrorTypeNotOwn => {
                "Name the failure by an error type of the kind's own code, which opens with the kind's namespace."
            }
            Self::SchemaUnread => {
                "Mend the schema where the finding points and as its message says, so that it is one document, in the 2020-12 draft or in Draft 7, that the check reads."
            }
            Self::SchemaNotTaken => {
                "Write the schema in the form that the manifest page gives its place."
            }
            Self::DoesNotPass => {
                "Give a value that passes the schema, mended where the finding points."
            }
            Self::NotChecked => {
                "Leave out what this build does not check, or check the file with a build that checks it."
            }
        }
    }

    /// Returns the rule's example, as JSON: `given`, the texts of the files that the check is given, under `document`, with `lock_file` beside it or not, or `lock_file` or `manifest` alone; and `found`, every finding that the check makes of them, in the check's order, each as its `rule`, the given file that it is `of` and its place, `at`. The rule is among them.
    #[must_use]
    pub const fn example(self) -> &'static str {
        match self {
            Self::NotJson => include_str!("../../rules/not_json.json"),
            Self::NotUnicode => include_str!("../../rules/not_unicode.json"),
            Self::OutOfBounds => include_str!("../../rules/out_of_bounds.json"),
            Self::WrongFormatVersion => include_str!("../../rules/wrong_format_version.json"),
            Self::StatedTwice => include_str!("../../rules/stated_twice.json"),
            Self::FieldNotTaken => include_str!("../../rules/field_not_taken.json"),
            Self::FieldNotStated => include_str!("../../rules/field_not_stated.json"),
            Self::BothStated => include_str!("../../rules/both_stated.json"),
            Self::WrongForm => include_str!("../../rules/wrong_form.json"),
            Self::NotOneOf => include_str!("../../rules/not_one_of.json"),
            Self::NotAName => include_str!("../../rules/not_a_name.json"),
            Self::NotParsed => include_str!("../../rules/not_parsed.json"),
            Self::ExpressionNotAllowed => include_str!("../../rules/expression_not_allowed.json"),
            Self::ExpressionNotTaken => include_str!("../../rules/expression_not_taken.json"),
            Self::PathAsText => include_str!("../../rules/path_as_text.json"),
            Self::NoSource => include_str!("../../rules/no_source.json"),
            Self::ReadNotAllowed => include_str!("../../rules/read_not_allowed.json"),
            Self::NotAnAncestor => include_str!("../../rules/not_an_ancestor.json"),
            Self::UnknownReference => include_str!("../../rules/unknown_reference.json"),
            Self::NoManifest => include_str!("../../rules/no_manifest.json"),
            Self::OwnKindManifest => include_str!("../../rules/own_kind_manifest.json"),
            Self::Cycle => include_str!("../../rules/cycle.json"),
            Self::NoTrigger => include_str!("../../rules/no_trigger.json"),
            Self::InEdgeNotTaken => include_str!("../../rules/in_edge_not_taken.json"),
            Self::NoInEdge => include_str!("../../rules/no_in_edge.json"),
            Self::NoOutEdge => include_str!("../../rules/no_out_edge.json"),
            Self::ErrorEdgeWithoutContinue => {
                include_str!("../../rules/error_edge_without_continue.json")
            }
            Self::PortReserved => include_str!("../../rules/port_reserved.json"),
            Self::ErrorTypeNotOwn => include_str!("../../rules/error_type_not_own.json"),
            Self::SchemaUnread => include_str!("../../rules/schema_unread.json"),
            Self::SchemaNotTaken => include_str!("../../rules/schema_not_taken.json"),
            Self::DoesNotPass => include_str!("../../rules/does_not_pass.json"),
            Self::NotChecked => include_str!("../../rules/not_checked.json"),
        }
    }
}
