// SPDX-License-Identifier: Apache-2.0
//! The variables that tell a caller its server, its space and its credential, by the names that command line §6 gives them, and the source of the credential that two of them give, which are not to be given together: where both are, [`Source::of`] gives [`BothGiven`] in place of a source.

use std::ffi::OsStr;
use std::path::PathBuf;

use crate::Source;

/// The variable of the server's address.
pub const SERVER_VARIABLE: &str = "KINEGRAPH_SERVER";

/// The variable of the space.
pub const SPACE_VARIABLE: &str = "KINEGRAPH_SPACE";

/// The variable that holds the credential.
pub const CREDENTIAL_VARIABLE: &str = "KINEGRAPH_CREDENTIAL";

/// The variable that names the file that holds the credential.
pub const CREDENTIAL_FILE_VARIABLE: &str = "KINEGRAPH_CREDENTIAL_FILE";

/// Both variables of the credential are given, where one alone may be. A caller refuses it as its page says, `invalid_variable` of [`CREDENTIAL_FILE_VARIABLE`] (command line §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BothGiven;

impl Source {
    /// Returns where the credential is read, from the values of the two variables of the credential: `given`, of [`CREDENTIAL_VARIABLE`], and `named`, of [`CREDENTIAL_FILE_VARIABLE`]; none where neither is given.
    ///
    /// # Errors
    ///
    /// [`BothGiven`] where both are.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// use kinegraph_exchange::{BothGiven, Source};
    ///
    /// assert!(matches!(Source::of(None, Some(OsStr::new("credential.txt"))), Ok(Some(Source::File(_)))));
    /// assert!(matches!(Source::of(None, None), Ok(None)));
    /// assert_eq!(Source::of(Some(OsStr::new("a")), Some(OsStr::new("b"))).err(), Some(BothGiven));
    /// ```
    pub fn of(given: Option<&OsStr>, named: Option<&OsStr>) -> Result<Option<Self>, BothGiven> {
        match (given, named) {
            (Some(_), Some(_)) => Err(BothGiven),
            (Some(given), None) => Ok(Some(Self::Given(given.to_owned()))),
            (None, Some(named)) => Ok(Some(Self::File(PathBuf::from(named)))),
            (None, None) => Ok(None),
        }
    }
}
