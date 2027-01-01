// SPDX-License-Identifier: Apache-2.0
//! The answer to a request that asks who its principal is: `whoami` (principals §3, API §7.4).
//!
//! A credential for one space is answered with that space and its role there. A credential for every space is answered with its role in every space, and with each space in which something was deployed, which the port [`DeployedSpaces`] says. The development identity is answered as such a credential is, with `dev` written where a role is. Only those two ask the port.

use std::collections::BTreeMap;

use access::Whoami;
use deployed_spaces::{DeployedSpaces, NotRead};
use principals::{Principal, Spaces, Standing};

/// Returns what `whoami` answers `principal`, asking `deployed` for the spaces in which something was deployed where the principal is in every space.
///
/// # Errors
///
/// [`NotRead`], as the port answers it, where the port does not say the spaces.
pub async fn whoami(
    principal: &Principal,
    deployed: &impl DeployedSpaces,
) -> Result<Whoami, NotRead> {
    Ok(match principal.standing() {
        Standing::Development => Whoami::Development {
            deployed: deployed.spaces().await?,
        },
        Standing::Credential {
            role,
            spaces: Spaces::Every,
        } => Whoami::EverySpace {
            principal: principal.name().to_owned(),
            role: *role,
            deployed: deployed.spaces().await?,
        },
        Standing::Credential {
            role,
            spaces: Spaces::One(space),
        } => Whoami::Spaces {
            principal: principal.name().to_owned(),
            roles: BTreeMap::from([(space.clone(), *role)]),
        },
    })
}
