// SPDX-License-Identifier: Apache-2.0
//! The answer to a request that asks who its principal is: `whoami` (principals §3, API §7.4).
//!
//! A credential for one space is answered with that space and its role there. A credential for every space, and the development identity with it, is answered with its role in every space, and with each space in which something was deployed, which the port [`DeployedSpaces`] says; the development identity's role is written `dev`. Only such a credential asks the port.

use std::collections::BTreeMap;

use access::{Whoami, WhoamiRole};
use deployed_spaces::{DeployedSpaces, Unavailable};
use principals::{Principal, Scope, Standing};

/// Returns what `whoami` answers `principal`, asking `deployed` for the spaces in which something was deployed where the principal is in every space.
///
/// # Errors
///
/// [`Unavailable`] where the port does not answer.
pub async fn whoami(
    principal: &Principal,
    deployed: &impl DeployedSpaces,
) -> Result<Whoami, Unavailable> {
    let role = match principal.standing() {
        Standing::Development => WhoamiRole::Dev,
        Standing::Listed {
            role,
            scope: Scope::Every,
        } => WhoamiRole::Role(*role),
        Standing::Listed {
            role,
            scope: Scope::One(space),
        } => {
            return Ok(Whoami::Spaces {
                principal: principal.name().to_owned(),
                roles: BTreeMap::from([(space.clone(), *role)]),
            });
        }
    };
    Ok(Whoami::EverySpace {
        principal: principal.name().to_owned(),
        role,
        deployed: deployed.spaces().await?,
    })
}
