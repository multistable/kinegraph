// SPDX-License-Identifier: Apache-2.0
//! Which role holds which permission, against the table of principals §3.

use access::{Permission, Role};
use kinegraph_principals::holds;

/// The page that states the table, as the repository holds it.
const PRINCIPALS: &str = include_str!("../../../../../../../docs/spec/principals.md");

/// Returns, for each permission of the page's table of §3 in its order, the roles whose column says `yes`, or none where the page has no such table.
fn table(page: &str) -> Option<Vec<(String, Vec<String>)>> {
    let start = page.find("| Permission | Lets a principal |")?;
    let mut rows = page
        .get(start..)?
        .lines()
        .take_while(|line| line.starts_with('|'))
        .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>());
    let header = rows.next()?;
    let roles = header.get(3..header.len().checked_sub(1)?)?.to_vec();
    rows.skip(1)
        .map(|row| {
            let permission = row.get(1)?.trim_matches('`').to_owned();
            let given = roles
                .iter()
                .zip(row.get(3..)?)
                .filter(|&(_, cell)| *cell == "yes")
                .map(|(role, _)| (*role).to_owned())
                .collect();
            Some((permission, given))
        })
        .collect()
}

/// Each role holds the permissions that the page's table gives it, and no other.
///
/// Scenario: the table of principals §3 is read, and for each of its eleven permissions the roles whose column says `yes` are compared with the roles that hold it.
///
/// Expected behavior:
/// - the eleven rows, in the table's order, each with the roles that hold its permission.
#[test]
fn each_role_holds_what_the_pages_table_gives_it() {
    let held: Vec<(String, Vec<String>)> = Permission::ALL
        .iter()
        .map(|&permission| {
            let name = serde_json::to_value(permission).unwrap();
            let roles = (Role::ALL.iter())
                .filter(|&&role| holds(role, permission))
                .map(|role| role.name().to_owned())
                .collect();
            (name.as_str().unwrap().to_owned(), roles)
        })
        .collect();

    assert_eq!(held, table(PRINCIPALS).unwrap());
}
