// SPDX-License-Identifier: Apache-2.0
//! The words of what a worker is told: where it asks when it is told no server, how an address and a space are written in a refusal, and why a credential is none (command line §5, §6).
//!
//! An address's form, and what a credential is, are `kinegraph_exchange`'s: an address is `http://` or `https://`, a host, and a port, from 1 to 65535, and nothing else; a credential is what its variable or its file holds, less the white space around it, and is none where what is left is empty, not UTF-8, longer than 8 KiB (`access::LONGEST_CREDENTIAL`), or holds white space inside or a control character, white space being what Python's `str.isspace` takes, so that both libraries judge one credential alike.

use exchange::Unusable;

/// Where a server in development listens, written once for [`DEVELOPMENT`] and for the example of [`ADDRESS`].
macro_rules! development {
    () => {
        "http://127.0.0.1:5463"
    };
}

/// Where a server in development listens, and so where a worker that is told none asks.
pub(crate) const DEVELOPMENT: &str = development!();

/// How an address is written, said in each refusal of one.
pub(crate) const ADDRESS: &str = concat!(
    "`http://` or `https://`, a host, and a port where it is not the scheme's own, such as `",
    development!(),
    "`"
);

/// How a space's name is written, said in each refusal of one.
pub(crate) const SPACE: &str = "a space's name, of text that UTF-8 writes";

/// Returns why what a variable or a file holds is no credential, as the refusal of a start says it after the variable or the file.
pub(crate) fn unusable_said(why: &Unusable) -> String {
    match why {
        Unusable::Empty => "holds no credential: it is empty".to_owned(),
        Unusable::NotUtf8 => "holds text that is not UTF-8".to_owned(),
        Unusable::TooLong => "holds no credential: it is longer than 8 KiB".to_owned(),
        Unusable::WhiteSpace => "holds no credential: it holds white space inside".to_owned(),
        Unusable::ControlCharacter => {
            "holds no credential: it holds a control character".to_owned()
        }
        Unusable::Unreadable(error) => format!("cannot be read: {error}"),
    }
}
