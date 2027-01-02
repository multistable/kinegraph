// SPDX-License-Identifier: Apache-2.0
//! The rules: the name of what the check found, one of a list that is generated for every client, to which a later release may add, which a finding writes as its `rule` (types §3).
//!
//! Each rule has a title, which says what was found, and a fix, which says how it is mended, each the same every time; and an example, `rules/<rule>.json` in this crate: what the check is given, as the texts of its files, and every finding that the check makes of it, in the check's order. The sentences are the same each time that a rule is found, so a client never reads them to learn what is wrong at a place: that is the finding's `message`. A title speaks of the file, and a fix names no value of a document: where it points, it points at what the finding says.
//!
//! One list makes the rules, [`Rule::ALL`] and each rule's name, title, fix and example, so that none of them holds a rule that another lacks. A rule is added by an entry of the list and its example, which a test of the examples' file names asks for.

use serde::Serialize;

/// The form of a name of lower-case words joined by `_`, as a schema's pattern: a finding's rule
/// is written in it, and so is a problem's reason.
pub const LOWER_WORDS_PATTERN: &str = "^[a-z]+(_[a-z]+)*$";

/// Makes the rules from one list of them, each with its name, its title and its fix: the enum, [`Rule::ALL`] in the list's order, and each rule's name, title, fix and example.
macro_rules! rules {
    ($($case:ident = $name:literal { title: $title:literal, fix: $fix:literal, },)*) => {
        /// The name of what the check found, one of a list that is generated for every client, to which a later release may add. Each is described by its title.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
        pub enum Rule {
            $(#[doc = $title] #[serde(rename = $name)] $case,)*
        }

        impl Rule {
            /// Every rule, in the order of the list that is generated for every client: the order of the one list that makes the rules.
            pub const ALL: &'static [Self] = &[$(Self::$case,)*];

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
                    $(Self::$case => $name,)*
                }
            }

            /// Returns the rule's title: one sentence that says what was found.
            #[must_use]
            pub const fn title(self) -> &'static str {
                match self {
                    $(Self::$case => $title,)*
                }
            }

            /// Returns the rule's fix: one sentence that says how what was found is mended.
            #[must_use]
            pub const fn fix(self) -> &'static str {
                match self {
                    $(Self::$case => $fix,)*
                }
            }

            /// Returns the rule's example, as JSON: `given`, the texts of the files that the check is given, under `document`, with `lock_file` beside it or not, or `lock_file` or `manifest` alone; and `found`, every finding that the check makes of them, in the check's order, each as its `rule`, the given file that it is `of` and its place, `at`. The rule is among them.
            #[must_use]
            pub const fn example(self) -> &'static str {
                match self {
                    $(Self::$case => include_str!(concat!("../rules/", $name, ".json")),)*
                }
            }
        }
    };
}

rules! {
    NotJson = "not_json" {
        title: "The file is not JSON, or holds no value.",
        fix: "Write the file as JSON, mending what the finding's message says is wrong.",
    },
    NotUnicode = "not_unicode" {
        title: "A `\\u` escape in the file writes half of a surrogate pair alone, which no Unicode text can hold.",
        fix: "Write the high half, `\\uD800` to `\\uDBFF`, and at once after it the low half, `\\uDC00` to `\\uDFFF`, or write the character itself.",
    },
    OutOfBounds = "out_of_bounds" {
        title: "A number, a length, a depth or a count is outside the bounds that its page states.",
        fix: "Bring the value within the bounds that the page of the file's format states for its place.",
    },
    WrongFormatVersion = "wrong_format_version" {
        title: "The file states a version of its format other than 1, the one version that the format has.",
        fix: "Write the format's version as 1, and the rest of the file in the form that version 1 gives it.",
    },
    StatedTwice = "stated_twice" {
        title: "The file states twice what it may state once.",
        fix: "Keep one of the two, or tell them apart where both are meant, and mend what names the one that changes.",
    },
    FieldNotTaken = "field_not_taken" {
        title: "An object holds a field that it does not take where it stands.",
        fix: "Take the field out, or write it where the page of the file's format takes it, by the name that the page gives it.",
    },
    FieldNotStated = "field_not_stated" {
        title: "An object does not state a field that it must state.",
        fix: "State the field that the finding names, in the form that the page of the file's format gives it.",
    },
    BothStated = "both_stated" {
        title: "An object states both of two fields, of which it takes one.",
        fix: "Keep the field that is meant, and take the other out.",
    },
    WrongForm = "wrong_form" {
        title: "A value is not of the form that its place takes.",
        fix: "Write the value in the form that the page of the file's format gives its place.",
    },
    NotOneOf = "not_one_of" {
        title: "A word is not one of those that its place takes.",
        fix: "Write one of the words that the finding lists.",
    },
    NotAName = "not_a_name" {
        title: "A name is not written in its form.",
        fix: "Write the name in the form that the page of the file's format gives it, and mend what names it.",
    },
    NotParsed = "not_parsed" {
        title: "The text of an expression, of a path or of a pattern does not parse.",
        fix: "Write the text in its language's grammar, mended where the finding says that it stops.",
    },
    ExpressionNotAllowed = "expression_not_allowed" {
        title: "An expression writes what no expression may: a function, a name that it may not call, `??` or `?:`, or `$toMillis` otherwise than as the document page states.",
        fix: "Write the expression without it, in the form that the document page gives in its place.",
    },
    ExpressionNotTaken = "expression_not_taken" {
        title: "An expression stands where only a literal may.",
        fix: "Write a literal in its place.",
    },
    PathAsText = "path_as_text" {
        title: "A literal text is a path from a source, where an expression may stand, and a text is never read as an expression.",
        fix: "Write the path as an expression: an object whose one key, `$expr`, holds the path without its opening `$.`.",
    },
    NoSource = "no_source" {
        title: "A read names no source.",
        fix: "Start each read at the key of a source, naming after `steps` a node's id and then `output`, `successful`, `skipped`, `upstream_failed` or `error`; write no `%` as a step; and call a function at the whole of what the expression is given by its own name, with its arguments, as the document page states.",
    },
    ReadNotAllowed = "read_not_allowed" {
        title: "A read names a source or a port that its reader may not read where it stands.",
        fix: "Read only what the document page lets this reader read where it stands.",
    },
    NotAnAncestor = "not_an_ancestor" {
        title: "A read names a node from which no path of edges leads to its reader.",
        fix: "Read a node from which a path of edges leads to the reader, or lead such a path from the node that is read.",
    },
    UnknownReference = "unknown_reference" {
        title: "The file names a node, a port, a field or a kind that is not there.",
        fix: "Name one that is there, or state the one that is named.",
    },
    NoManifest = "no_manifest" {
        title: "The lock file holds no manifest of a kind with a namespace that the document names.",
        fix: "Add the kind's manifest to the lock file and check again: its worker's program gives it when started with `--manifests`, and a provider's kind has its from the provider's catalogue, as the manifest page says.",
    },
    OwnKindManifest = "own_kind_manifest" {
        title: "The lock file holds a manifest of one of kinegraph's own kinds, whose manifest the check carries.",
        fix: "Take the manifest out of the lock file.",
    },
    Cycle = "cycle" {
        title: "The edges make a cycle, and a graph has none.",
        fix: "Take out an edge of the cycle, or lead it to a node from which no path comes back.",
    },
    NoTrigger = "no_trigger" {
        title: "The document holds no trigger, and a run starts from one.",
        fix: "Add a trigger, and lead an edge from it to the node where a run begins.",
    },
    InEdgeNotTaken = "in_edge_not_taken" {
        title: "An edge enters a node that takes none from where this edge leaves.",
        fix: "Lead the edge to another node, or take it out.",
    },
    NoInEdge = "no_in_edge" {
        title: "No edge enters a node that takes one.",
        fix: "Lead an edge to the node from one before it, or take the node out.",
    },
    NoOutEdge = "no_out_edge" {
        title: "No edge leaves a port that must have an out-edge, as each port that a switch's case or default names must.",
        fix: "Lead an edge from the port, or take out what names the port.",
    },
    ErrorEdgeWithoutContinue = "error_edge_without_continue" {
        title: "An edge leaves the port `error` of a node that does not say `on_error: continue`.",
        fix: "Say `\"on_error\": \"continue\"` on the node that the edge leaves, or take the edge out.",
    },
    PortReserved = "port_reserved" {
        title: "A port has a name that is kept for a failure: `error` in a switch, and `error` or `failed`, with the case of letters ignored, in a manifest.",
        fix: "Give the port another name.",
    },
    ErrorTypeNotOwn = "error_type_not_own" {
        title: "A failure's error type is one that the engine makes, or does not open with its kind's namespace.",
        fix: "Name the failure by an error type of the kind's own code, which opens with the kind's namespace.",
    },
    SchemaUnread = "schema_unread" {
        title: "The check cannot read a schema.",
        fix: "Mend the schema where the finding points and as its message says, so that it is one document, in the 2020-12 draft or in Draft 7, that the check reads.",
    },
    SchemaNotTaken = "schema_not_taken" {
        title: "A schema can be read, and is not of the form that its place takes.",
        fix: "Write the schema in the form that the manifest page gives its place.",
    },
    DoesNotPass = "does_not_pass" {
        title: "A value does not pass the schema that it is held to.",
        fix: "Give a value that passes the schema, mended where the finding points.",
    },
    NotChecked = "not_checked" {
        title: "This build does not check what stands here, and says nothing of whether it is right.",
        fix: "Leave out what this build does not check, or check the file with a build that checks it.",
    },
}

impl Rule {
    /// Returns the rule that has the name, or none where no rule has it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|rule| rule.name() == name)
    }
}
