// SPDX-License-Identifier: Apache-2.0
//! What the tests of what a worker is told give it: its variables, the namespaces of its kinds, the folder that its program runs in, and folders for their files.

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::path::PathBuf;

use kinegraph_sdk_temporal::{Named, NotTold, Of, Told};

/// The variable of Temporal's address.
pub(crate) const ADDRESS: &str = "KINEGRAPH_RUNNER_TEMPORAL_ADDRESS";

/// The variable of the Temporal namespace.
pub(crate) const NAMESPACE: &str = "KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE";

/// The variable of TLS.
pub(crate) const TLS: &str = "KINEGRAPH_RUNNER_TEMPORAL_TLS";

/// The variable of the file of certificates.
pub(crate) const CA: &str = "KINEGRAPH_RUNNER_TEMPORAL_CA";

/// The variable of the file of the API key.
pub(crate) const KEY: &str = "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE";

/// The variable of the space.
pub(crate) const SPACE: &str = "KINEGRAPH_SPACE";

/// An address of Temporal, in its form.
pub(crate) const THERE: &str = "127.0.0.1:7233";

/// What the address takes, as a refusal says it.
pub(crate) const HOST_AND_PORT: &str = "a host and a port, as `127.0.0.1:7233`";

/// Returns the variables of the names and the values given.
pub(crate) fn variables(pairs: &[(&str, &str)]) -> HashMap<OsString, OsString> {
    (pairs.iter())
        .map(|(name, value)| (OsString::from(name), OsString::from(value)))
        .collect()
}

/// Returns what a worker that carries kinds of `shop` alone is told, its program's folder never asked for.
pub(crate) fn told(named: &Named, pairs: &[(&str, &str)]) -> Result<Told, NotTold> {
    let shop = BTreeSet::from(["shop".to_owned()]);
    Told::read(named, &shop, &variables(pairs), &|| {
        panic!("no path that is told is relative")
    })
}

/// Returns what the code of a worker names where it names [`THERE`] as the address and nothing else.
pub(crate) fn there() -> Named {
    Named {
        address: Some(THERE.to_owned()),
        ..Named::default()
    }
}

/// Returns what a refusal of `variable`, which takes `expected`, is of.
pub(crate) fn of_variable(variable: &'static str, expected: &str) -> Of {
    Of::Variable {
        variable,
        expected: expected.to_owned(),
    }
}

/// Returns what a refusal of `argument`, which takes `expected`, is of.
pub(crate) fn of_argument(argument: &'static str, expected: &str) -> Of {
    Of::Argument {
        argument,
        expected: expected.to_owned(),
    }
}

/// Returns an empty folder of the test `test`'s own, in the folder that cargo gives the tests.
pub(crate) fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sdk-temporal-{}", std::process::id()))
        .join(test);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}
