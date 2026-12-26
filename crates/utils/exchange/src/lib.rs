// SPDX-License-Identifier: Apache-2.0
//! One request to a server and its reply, over a connection of its own, and what it is made from.
//!
//! An [`Address`] is a server's address as it is written. A [`credential`] is read from a [`Source`], a variable's text or a file, and judged, or found [`Unusable`]. A [`Peer`] is the server at the other end of an exchange: an address with the certificates that verify it where it is `https://`, read once; and [`Peer::exchanged`] sends it one `POST` and reads its reply: TCP, then TLS where the address is `https://`, then HTTP/1.1, which closes after the reply. Why no reply came is said as [`Unreplied`], in the words of io, rustls and hyper.
//!
//! It holds of its callers only what every one of them does: a call's form (API §1), the credential's `Bearer` header (principals §2), and what a credential is (command line §5, §6). It holds no path, no reason, no sentence of a refusal, and no bound on time. A caller makes the path, words each failure as its own refusal, and bounds the exchange as its page says. It installs nothing for the whole process: no crypto provider, no runtime and no hook. An exchange runs on the runtime of the program that asks for it, which tokio's sockets and time must be enabled on.

mod address;
mod credential;
mod peer;

pub use address::Address;
pub use credential::{Source, Unusable, credential};
pub use peer::{Peer, Replied, Unreplied};
