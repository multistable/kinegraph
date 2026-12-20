// SPDX-License-Identifier: Apache-2.0
//! The names of the roles, the permissions and the checks, against `docs/spec/principals.md`.

use kinegraph_access::{Check, NotARole, Permission, Role};
use serde::Serialize;

/// The page that states the names, as the repository holds it.
const PRINCIPALS: &str = include_str!("../../../../../docs/spec/principals.md");

/// Returns the words that a text writes in backticks, in its order.
fn quoted(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Returns the cells of each row of the table whose header opens with `header`, the header's own first, or none where the page has no such table.
fn table(page: &str, header: &str) -> Option<Vec<Vec<String>>> {
    let start = page.find(header)?;
    let rows = page
        .get(start..)?
        .lines()
        .take_while(|line| line.starts_with('|'));
    Some(
        rows.filter(|line| !line.starts_with("|---") && !line.starts_with("|:"))
            .map(|line| line.split('|').map(|cell| cell.trim().to_owned()).collect())
            .collect(),
    )
}

/// Returns the names of a closed set, as its type writes them, or none where one is not written as a text.
fn written<T: Serialize>(all: &[T]) -> Option<Vec<String>> {
    all.iter()
        .map(|one| Some(serde_json::to_value(one).ok()?.as_str()?.to_owned()))
        .collect()
}

/// Returns the roles and the permissions that the page's table of §3 names, each in its order.
fn roles_and_permissions(page: &str) -> Option<(Vec<String>, Vec<String>)> {
    let table = table(page, "| Permission | Lets a principal |")?;
    let (header, rows) = table.split_first()?;
    let roles = header.get(3..header.len().checked_sub(1)?)?.to_vec();
    let permissions = rows
        .iter()
        .map(|row| quoted(row.get(1)?).first().cloned())
        .collect::<Option<_>>()?;
    Some((roles, permissions))
}

/// Returns the checks that the page names: those of a signed credential's table in their order (§2.1), then `listed` (§2.3).
fn checks(page: &str) -> Option<Vec<String>> {
    let table = table(page, "| | Check | It fails where |")?;
    let mut checks: Vec<String> = table
        .iter()
        .skip(1)
        .flat_map(|row| row.get(2).map_or_default(|cell| quoted(cell)))
        .collect();
    if !page.contains("at the check `listed`") {
        return None;
    }
    checks.push("listed".to_owned());
    Some(checks)
}

/// The roles and the permissions are those of the page's table, in its order, each by the name that the page writes.
///
/// Scenario: the table of principals §3 is read, and its columns of roles and its rows of permissions are compared with the types; each role's name is compared with what the type writes.
///
/// Expected behavior:
/// - the four roles, in the table's order;
/// - the eleven permissions, in the table's order;
/// - each role's name is what it writes.
#[test]
fn the_roles_and_the_permissions_are_the_pages() {
    let (roles, permissions) = roles_and_permissions(PRINCIPALS).unwrap();

    assert_eq!(written(&Role::ALL).unwrap(), roles);
    assert_eq!(written(&Permission::ALL).unwrap(), permissions);
    assert_eq!(Role::ALL.map(Role::name).to_vec(), roles);
}

/// The checks are those that the page names, in its order.
///
/// Scenario: the table of a signed credential's checks (principals §2.1) is read, with the check of a listed credential (§2.3), and compared with the type.
///
/// Expected behavior:
/// - the thirteen checks, in the page's order.
#[test]
fn the_checks_are_the_pages() {
    let checks = checks(PRINCIPALS).unwrap();

    assert_eq!(checks.len(), 13);
    assert_eq!(written(&Check::ALL).unwrap(), checks);
}

/// A table that the types do not state is found: a role more, a permission renamed, and a check more.
///
/// Scenario: the page is planted with one change at a time, and its names are compared with the types.
///
/// Expected behavior:
/// - each planted page differs from the types.
#[test]
fn a_planted_page_differs() {
    let renamed = PRINCIPALS.replacen("| `hand_in` |", "| `hand-in` |", 1);
    let added = PRINCIPALS.replacen("| admin | worker |", "| admin | worker | owner |", 1);
    let checked = PRINCIPALS.replacen("| 2 | `algorithm` |", "| 2 | `algorithm`, `size` |", 1);
    assert!(
        [&renamed, &added, &checked]
            .iter()
            .all(|page| page.as_str() != PRINCIPALS)
    );

    assert_ne!(
        roles_and_permissions(&renamed).map(|(_, permissions)| permissions),
        written(&Permission::ALL)
    );
    assert_ne!(
        roles_and_permissions(&added).map(|(roles, _)| roles),
        written(&Role::ALL)
    );
    assert_ne!(checks(&checked), written(&Check::ALL));
}

/// A role is read by its name, and by nothing else.
///
/// Scenario: each role's name is read, and so are a name in another case, the development identity's name, and an empty text.
///
/// Expected behavior:
/// - each name gives its role;
/// - `Admin`, `dev` and the empty text name none.
#[test]
fn a_role_is_read_by_its_name_alone() {
    for role in Role::ALL {
        assert_eq!(role.name().parse(), Ok(role));
    }
    for text in ["Admin", "dev", ""] {
        assert_eq!(text.parse::<Role>(), Err(NotARole), "{text:?}");
    }
}
