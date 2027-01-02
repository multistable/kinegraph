// SPDX-License-Identifier: Apache-2.0
//! The [`Tree`] of a build's leaves, in its groups, the reader of an invocation's words against it, [`read`], the lines of what the tree answers itself (`describe`, the listing and the version) and of a leaf that ran (its result and a refusal of its own), the [`Names`] of the six kinds that `describe` answers, the words read from the pages that the host hands it, the `ready` event of a leaf that stays, the cut of a text that the caller gave, the reader of a file that it names and the files that a leaf takes of the paths that it is given, and the writer of a line with its exit class and of an event, [`print()`] (command line §1, §2, §5, §7, §10).
//!
//! [`read`] reads the words after the program's name against the tree, as command line §5 says, and gives what they ask for, an [`Invocation`], or why they are refused, a [`Misread`]; [`read_judged`] reads them so too, each value judged as its word is read by the [`Forms`] that the caller gives for its leaf, so that a value that does not fit is refused in its place among the words. It refuses in the page's order: `invalid_word`, then `unknown_leaf`, then `unknown_option`. It reads no variable, so `invalid_variable`, which the page judges next, is the caller's to judge before it answers `--help`, reading none whose option the words give, which [`Invocation::gives`] says (command line §6), and [`variable_line`] gives its line, of a leaf or of words that name none; and `invalid_argument`, which the page judges after `--help`, is held until the caller asks for it: in [`Asked::Run`], for a leaf's arguments, or as [`Asked::Refused`], for a switch given a value where no leaf is named. The arguments of [`Asked::Run`] hold each value whole, as the leaf runs with it. A refusal's next actions are made from the tree alone, never from a word as the caller wrote it (command line §10), and a text that the caller gave is carried no longer than its first 128 characters.
//!
//! The tree answers three things of its own. [`describe`] gives what `describe` answers for a name: the program's description, which the caller hands it, the description of the leaf whose path it is, or a name's senses, read from the [`Names`] of the six kinds of command line §7, which the caller makes from its tree and the [`Lists`] that it hands them, the pages of the specification among them, whose rows of a form that the reader does not know [`unread`] names; and [`description_line`] gives its line; [`listing_line`] gives the listing of the tree's first words, in its groups, or of the leaves under the first words of paths; and [`version_line`] the program's version. A leaf's arguments in a line are cut by [`carried`], and any other text that the caller gave by [`cut()`], a path by [`cut_path`], wherever a line's details are made. A file that the caller names is read in two steps: [`resolved`] reads its path from the folder that the program was started in, and [`file_text`] or [`file_text_within`] its text, or [`file_toml`] its table of TOML, or says why it gives none, [`NotText`]. [`read_within`] reads a stream within a bound. [`read_taken`] hands the leaf each file that it takes of the paths that it is given, of a folder those whose names end as the leaf says, path by path in the order given, each file once by [`same_file`], the file that the system resolves its path to (command line §8), and [`read_in_folder`] those of one folder, none where it holds none; [`one_folder`] judges the one folder that a leaf takes, a file there being `invalid_argument` and nothing there `no_file`; [`path_judged`] refuses an empty path as its word is read, and [`NotText::refusal`] is the leaf's refusal of what was not read.
//!
//! A leaf that ran says its result by [`result_line`], with no next action, or by [`result_line_then`], with the next actions that the leaf gives, a page of a list by [`page_line`], with as many of its items as fit and the next actions that the leaf gives, and a result that may be past its line by [`kept_line`], with its cut in its place where it is, and a refusal of its own, such as one of `check`, `test`, `init` or a leaf of `kinds`, or of its settings, its store or where it listens, by [`refusal_line`], followed by its description and the program's; a leaf that stays opens its events with [`ready_event`]. A leaf that asks a server says, each at the [`Place`] that it asked, what it passed through from the server's reply by [`passed_line`], with its cut, what fits a line, where the whole is past the line's bound, the file that `--out` wrote by [`out_line`], each with the next actions that it gives, and a refusal, its own or a server's problem, by [`refused_line`], with a problem's details cut to the bound; a next action that names a value found, not one of its words, writes it as one shell word by [`shell_word`], [`describe_leaf`] gives the next action that describes a leaf, and [`dev_of`] the one that serves a project's folder with `dev`.
//!
//! [`print()`] writes a line on the stream that it is handed, with its one line feed, and gives the exit class that the program ends with: the line's, even where the system refuses the write (command line §4); [`print_event`] writes an event so, and gives what the system said of the write. Neither writes to a stream of its own: the stream is the caller's.
//!
//! # Examples
//!
//! ```
//! use std::collections::BTreeSet;
//! use std::ffi::OsString;
//!
//! use kinegraph_cli_runtime::{Asked, Tree, read};
//! use output::{Asks, Effect, EventName, Lasting, Leaf, LeafDescription};
//!
//! let serve = LeafDescription::new(Leaf {
//!     path: "serve".to_owned(),
//!     description: "Start a server.".to_owned(),
//!     template: "kinegraph serve [--listen <address>]".to_owned(),
//!     parameters: serde_json::from_str(r#"{"type":"object","properties":{"listen":{"type":"string"}}}"#)?,
//!     examples: vec!["kinegraph serve".to_owned()],
//!     effect: Effect::Write,
//!     untrusted: false,
//!     asks: Asks::NoServer,
//!     lasting: Lasting::Stays { events: BTreeSet::from([EventName::Ready, EventName::End]) },
//!     errors: Vec::new(),
//! })?;
//! let tree = Tree::new(vec![vec![serve]], &[])?;
//!
//! let words: Vec<OsString> = ["serve", "--listen=[::1]:5463"].map(OsString::from).into();
//! let invocation = read(&tree, &words).map_err(|misread| misread.command().to_owned())?;
//! let Asked::Run { leaf, args } = invocation.asked() else { return Err("serve runs".into()) };
//! assert_eq!(leaf.leaf().path, "serve");
//! assert_eq!(args.as_ref().ok(), serde_json::json!({"listen": "[::1]:5463"}).as_object());
//!
//! let refused = read(&tree, &["serv".into()]).err().ok_or("serv names no leaf")?;
//! assert_eq!(refused.refusal().reason().name(), "unknown_leaf");
//! assert_eq!(refused.next_actions()[0].command, "kinegraph describe serve");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod actions;
mod described;
mod fit;
mod given;
mod language;
mod listing;
mod misread;
mod names;
mod nearest;
mod parameters;
mod ran;
mod tree;
mod words;
mod write;

pub use actions::{describe_leaf, dev_of, shell_word};
pub use described::{DESCRIBE, describe, description_line};
pub use fit::fitting_start;
pub use given::{
    NO_START_FOLDER, NotText, carried, cut, cut_path, file_text, file_text_within, file_toml,
    one_folder, path_judged, read_in_folder, read_taken, read_within, resolved, same_file,
};
pub use language::unread;
pub use listing::{listing_line, version_line};
pub use misread::{Misread, variable_line};
pub use names::{Lists, Names};
pub use parameters::member_of;
pub use ran::{
    Place, kept_line, out_line, page_line, parted_line, passed_line, ready_event, refusal_line,
    refused_line, result_line, result_line_then,
};
pub use tree::{NotATree, Tree};
pub use words::{Asked, Expected, Forms, Invocation, read, read_judged};
pub use write::{Printed, print, print_event};
