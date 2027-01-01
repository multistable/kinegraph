// SPDX-License-Identifier: Apache-2.0
//! The client of a leaf that asks a server: what it is told, judged as command line §5 and §6 say, and each call that it makes (API §1, §3, §6).
//!
//! [`Variables::judged`] judges the three variables of command line §6, as the host does before it answers `--help`; [`form`] gives the forms of `--server` and `--space`, which the reader judges as it reads their words; [`Options::taken`] takes the two out of a leaf's arguments; and [`Client::told`] tells the client the server, the space and the credential, refusing a space that is not given, then a credential that is none. A space is a name of principals §1's form, which the client judges. [`Client::call`] makes one call in the space and answers its reply as JSON, or the refusal, [`Met`]: a server's problem whole, or the program's own reason where no problem came; a leaf that composes another meets [`Unnamed`] too, what no reason names, which the program says with no line. [`Client::place`] gives the server and the space that the line names, and [`Client::asking`] the words with which a next action asks them again. [`ASKED`], [`template`] and [`parameters`] give what such a leaf's description holds of what it is told; [`DEVELOPMENT_SPACE`] is the space that `dev` deploys to, which each of its examples asks about. [`reasons`] gives the reasons that a leaf that asks a server can meet: the program's own, and those that any call in a space may answer, with the leaf's call's own.
//!
//! [`Object`] reads an object that an option takes, and [`AnyValue`] any JSON value, each from its JSON text, a file or standard input (command line §8), which [`OBJECT_DESCRIBED`] and [`ANY_VALUE_DESCRIBED`] say in the option's description, and [`written_out`] writes a whole result to the file that `--out` names (command line §10 item 5), each through the [`Files`] of the caller's side. A host hands the program the judged variables, its own and the caller's side of the files as [`Asking`], and [`line`](fn@line) runs a [`Leaf`] as the program does: it takes `--server`, `--space` and `--out` out of the leaf's words, tells the client once, runs the leaf's work through [`within`], on a runtime of its own, within the time that its description states, past which [`timed_out`] gives its refusal (command line §7), and makes the line of what the leaf [`Passed`] back, writing the file of `--out` itself, or of what it met. A leaf builds no client and writes no file of `--out`. A [`Fault`] is the program's own, where a line is not made.
//!
//! Laws:
//! - an option wins over its variable, and a variable whose option is given is not read;
//! - the credential is read once for an invocation, and a leaf whose credential is none asks nothing;
//! - a call is made once, and its reply waited for 60 seconds beyond the time for which it asks the server to hold it;
//! - an `https://` server is verified against the machine's certificates, and nothing is asked of one that does not pass.
//!
//! # Examples
//!
//! ```
//! use std::collections::HashMap;
//!
//! use kinegraph_cli_client::{Client, Options, Variables};
//!
//! let variables = HashMap::from([("KINEGRAPH_SPACE".into(), "dev".into())]);
//! let judged = Variables::judged(&variables, |_| false).map_err(|_| "the variables pass")?;
//! let client = Client::told(judged, Options::default(), &variables).map_err(|_| "the client is told")?;
//! let server = client.place().server.as_ref().ok_or("a server is asked")?;
//! assert_eq!(server.value, "http://127.0.0.1:5463");
//! assert_eq!(client.asking(), " --server http://127.0.0.1:5463 --space dev");
//! # Ok::<(), &str>(())
//! ```

mod call;
mod described;
mod files;
mod leaf;
mod told;

pub use call::{Met, Unnamed, reasons, reply_unread};
pub use described::{ASKED, DEVELOPMENT_SPACE, parameters, template};
pub use files::{
    ANY_VALUE_DESCRIBED, AnyValue, Files, OBJECT_DESCRIBED, Object, Written, written_out,
};
pub use leaf::{Asking, Fault, Leaf, Passed, line, timed_out, within};
pub use told::{Client, Options, Untold, Variables, form};
