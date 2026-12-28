// SPDX-License-Identifier: Apache-2.0
//! The password is read from its file each time a connection is made, and kept between none.

use std::fs;
use std::path::PathBuf;

use kinegraph_postgres::{Fault, Pool};

use crate::place::{database, run};

/// A file of the password that goes missing between two connections refuses the second, in a case of its own, and one that is there again lets the next be made.
///
/// Scenario: a pool of two connections, whose password's file is there, takes one and holds it; the file is removed, and a second is taken; the file is written again, and a third is taken. The tests' database asks for no password, so what the file holds is not judged.
///
/// Expected behavior:
/// - the first is taken;
/// - the second is `PasswordUnread`;
/// - the third is taken.
#[test]
fn the_password_is_read_from_its_file_at_each_connection() {
    let Some(mut tests) = database("password") else {
        return;
    };
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("postgres-password");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{}.txt", tests.schema.name()));
    fs::write(&file, "secret\n").unwrap();
    tests.password_file = Some(file.clone());

    let (first, second, third) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let first = pool.take().await;
        fs::remove_file(&file).unwrap();
        let second = pool.take().await.map(drop);
        fs::write(&file, "secret\n").unwrap();
        let third = pool.take().await.map(drop);
        (first.map(drop), second, third)
    });

    assert_eq!(first, Ok(()));
    assert!(
        matches!(second, Err(Fault::PasswordUnread { said: _ })),
        "{second:?}"
    );
    assert_eq!(third, Ok(()));
}
