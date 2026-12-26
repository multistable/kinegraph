// SPDX-License-Identifier: Apache-2.0
//! One request to a server and its reply, over a connection of its own, and what it is made from.
//!
//! An [`Address`] is a server's address as it is written, [`Address::FORM`] the sentence of how one is written, and [`DEVELOPMENT`] where a server in development listens. A [`credential`] is read from a [`Source`], a variable's text or a file, and judged, or found [`Unusable`]; [`Source::of`] says which, from the two variables of the credential, and refuses both as [`BothGiven`]. The four variables of command line §6 are named once, as [`SERVER_VARIABLE`], [`SPACE_VARIABLE`], [`CREDENTIAL_VARIABLE`] and [`CREDENTIAL_FILE_VARIABLE`]. A [`Peer`] is the server at the other end of an exchange: an address with the certificates that verify it where it is `https://`, read once; and [`Peer::exchanged`] sends it one `POST` at a call's path, which [`call_path`] writes from a space's name, quoted by [`quoted`], a context's and a call's, and reads its reply: TCP, then TLS where the address is `https://`, then HTTP/1.1, which closes after the reply. Why no reply came is said as [`Unreplied`], in the words of io, rustls and hyper.
//!
//! It holds of its callers only what every one of them does: a call's form, with a space's name as a segment of its path (API §1), the credential's `Bearer` header (principals §2), what a credential is (command line §5, §6), the names of the variables that tell a caller its server, its space and its credential, and that the credential's two are not given together (command line §6), where a caller that is told no server asks (command line §6), the certificates that verify an `https://` server, those that `SSL_CERT_FILE` and `SSL_CERT_DIR` name among the variables that it is given, or else the machine's, and how an address is written, which a caller's refusal of one says. It holds a call's path, and no call's name, no reason, no other sentence of a refusal, and no bound on time. A caller names its call, words each failure as its own refusal, and bounds the exchange as its page says. It installs nothing for the whole process: no crypto provider, no runtime and no hook. An exchange runs on the runtime of the program that asks for it, which tokio's sockets and time must be enabled on.

mod address;
mod credential;
mod peer;
mod variables;

pub use address::{Address, DEVELOPMENT};
pub use credential::{Source, Unusable, credential};
pub use peer::{Peer, Replied, Unreplied, call_path, quoted};
pub use variables::{
    BothGiven, CREDENTIAL_FILE_VARIABLE, CREDENTIAL_VARIABLE, SERVER_VARIABLE, SPACE_VARIABLE,
};
