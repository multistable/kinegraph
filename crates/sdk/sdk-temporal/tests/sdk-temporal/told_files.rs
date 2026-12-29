// SPDX-License-Identifier: Apache-2.0
//! What refuses a file that a worker for the Temporal runner is told, each the twin of the test of its name in `python/kinegraph/tests/sdk/temporal/test_told_files.py`.

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use kinegraph_sdk_temporal::{Named, NotTold, Told};

use crate::given::{
    ADDRESS, CA, KEY, THERE, TLS, folder, of_argument, of_variable, there, told, variables,
};

/// Each file's variable, its argument, what it takes, and why it takes none where TLS is off.
const FILES: [(&str, &str, &str, &str); 2] = [
    (
        CA,
        "ca",
        "a file of certificates that this machine reads",
        "the file of certificates verifies Temporal's certificate over TLS, which this worker does not speak to Temporal",
    ),
    (
        KEY,
        "api_key_file",
        "a file of the API key that this machine reads",
        "the API key is sent to Temporal over TLS alone, which this worker does not speak to Temporal",
    ),
];

/// Returns what the code names where it names `file` for the argument `argument`, with TLS as `tls`.
fn naming(argument: &str, file: &Path, tls: Option<bool>) -> Named {
    let file = Some(file.to_owned());
    let named = Named { tls, ..there() };
    match argument {
        "ca" => Named { ca: file, ..named },
        _ => Named {
            api_key_file: file,
            ..named
        },
    }
}

/// A file of certificates or of the API key where TLS is `false` refuses the start.
///
/// Scenario: TLS is left off, and the file is told by its variable, or named by the code; and the code names TLS as `false`, and the file is told by its variable.
///
/// Expected behavior:
/// - by the variable, the start is refused as `invalid_variable` of the variable, and by the code, as `invalid_argument` of the argument;
/// - each says what the file is to be where TLS is `false`, and how to mend it: where the code named TLS, by naming it as `true`, since TLS's variable is then not read.
#[test]
fn a_file_where_tls_is_off_refuses_the_start() {
    let file = folder("tls-off").join("held");
    std::fs::write(&file, "held").unwrap();
    let path = file.to_str().unwrap();
    let off = "no file where TLS is `false`";
    for (variable, argument, _, why) in FILES {
        let named_off = Named {
            tls: Some(false),
            ..there()
        };

        let by_variable = told(&there(), &[(variable, path)]).unwrap_err();
        let where_named = told(&named_off, &[(variable, path)]).unwrap_err();
        let by_code = told(&naming(argument, &file, None), &[]).unwrap_err();

        assert_eq!(by_variable.of, of_variable(variable, off));
        assert_eq!(
            by_variable.said,
            format!("unset {variable}, or set {TLS} to `true`: {why}")
        );
        assert_eq!(where_named.of, of_variable(variable, off));
        assert_eq!(
            where_named.said,
            format!("unset {variable}, or name `tls` as `true`: {why}")
        );
        assert_eq!(by_code.of, of_argument(argument, off));
        assert_eq!(
            by_code.said,
            format!("drop `{argument}`, or name `tls` as `true`: {why}")
        );
    }
}

/// A file of certificates or of the API key that cannot be read refuses the start (settings §4).
///
/// Scenario: TLS is on, and the variable of the file names what is not there, a folder, a file by a path that ends in `/` and by one that ends in `/.`, each of which names a folder, a path that holds a NUL, the null device, and a file that no one may read; and the code names the file that is not there.
///
/// Expected behavior:
/// - by the variable, each start is refused as `invalid_variable`, and by the code as `invalid_argument`, each saying what the file is to be;
/// - each says why the file cannot be read, and none repeats its path.
#[test]
fn a_ca_or_an_api_key_file_that_cannot_be_read_is_refused() {
    let folder = folder("unread");
    let (held, shut) = (folder.join("held"), folder.join("shut"));
    std::fs::write(&held, "held").unwrap();
    std::fs::write(&shut, "held").unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o0)).unwrap();
    let nul = format!("{}\0", held.display());
    let system = |path: &str| std::fs::File::open(path).unwrap_err().to_string();
    let gone = folder.join("gone");
    let paths = [
        (gone.display().to_string(), "it is not there".to_owned()),
        (folder.display().to_string(), "it is a folder".to_owned()),
        (
            format!("{}/", held.display()),
            "it names a folder, not a file".to_owned(),
        ),
        (
            format!("{}/.", held.display()),
            "it names a folder, not a file".to_owned(),
        ),
        (nul.clone(), format!("it is not read: {}", system(&nul))),
        ("/dev/null".to_owned(), "it is not a file".to_owned()),
        (
            shut.display().to_string(),
            format!("it is not read: {}", system(shut.to_str().unwrap())),
        ),
    ];
    for (variable, argument, takes, _) in FILES {
        for (path, why) in &paths {
            let pairs = [(ADDRESS, THERE), (TLS, "true"), (variable, path)];
            let refused = told(&Named::default(), &pairs).unwrap_err();

            assert_eq!(refused.of, of_variable(variable, takes));
            let said = format!("the file that {variable} names cannot be read: {why}");
            assert_eq!(refused.said, said);
        }
        let by_code = told(&naming(argument, &gone, Some(true)), &[]).unwrap_err();

        assert_eq!(by_code.of, of_argument(argument, takes));
        assert_eq!(
            by_code.said,
            format!("the file that `{argument}` names cannot be read: it is not there")
        );
    }
}

/// What the file of the API key holds refuses no start: a try judges it (worker §5).
///
/// Scenario: TLS is on, and the file of the API key holds nothing, a line ending alone, a space inside, a byte-order mark, a second line, or 8,193 bytes that no request's header may hold.
///
/// Expected behavior:
/// - the start is not refused, and the worker is told the file by its path.
#[test]
fn what_the_file_of_the_api_key_holds_refuses_no_start() {
    let key = folder("key-held").join("key");
    let long = [0_u8; 8193];
    for held in [
        &b""[..],
        b"\n",
        b"two words",
        b"\xef\xbb\xbfkey",
        b"key\nmore",
        &long,
    ] {
        std::fs::write(&key, held).unwrap();

        let read = told(&naming("api_key_file", &key, Some(true)), &[]).unwrap();

        assert_eq!(read.tls().unwrap().api_key_file(), Some(&*key));
    }
}

/// Returns what a worker is told by `named` and `pairs`, its program run in the folder `run_in`, where it is there.
fn told_in(named: &Named, pairs: &[(&str, &str)], run_in: Option<&Path>) -> Result<Told, NotTold> {
    let shop = BTreeSet::from(["shop".to_owned()]);
    let folder = || run_in.map(PathBuf::from);
    Told::read(named, &shop, &variables(pairs), &folder)
}

/// A file told by a relative path is told on by the path that holds in any folder (settings §1).
///
/// Scenario: TLS is on, and the two files are told by their names in the folder that the program runs in, one by its variable and one by the code.
///
/// Expected behavior:
/// - the worker is told each by its path from that folder.
#[test]
fn a_relative_file_is_found_from_the_folder_that_the_program_runs_in() {
    let folder = folder("relative");
    let (ca, key) = (folder.join("ca.pem"), folder.join("key"));
    std::fs::write(&ca, "held").unwrap();
    std::fs::write(&key, "held").unwrap();
    let named = naming("ca", Path::new("ca.pem"), Some(true));

    let read = told_in(&named, &[(KEY, "key")], Some(&folder)).unwrap();

    let tls = read.tls().unwrap();
    assert_eq!((tls.ca(), tls.api_key_file()), (Some(&*ca), Some(&*key)));
}

/// Where the program's folder is gone, an absolute file is taken and a relative one is refused.
///
/// Scenario: TLS is on, and the folder that the program runs in is gone. The two files are told by their absolute paths, one by its variable and one by the code; then one is told by a relative path, by its variable, and then by the code.
///
/// Expected behavior:
/// - the worker is told the two absolute paths;
/// - each relative one refuses the start, saying that the folder is gone, and not that the file is missing.
#[test]
fn only_a_relative_file_needs_the_folder_that_the_program_runs_in() {
    let folder = folder("folder-gone");
    let (ca, key) = (folder.join("ca.pem"), folder.join("key"));
    std::fs::write(&ca, "held").unwrap();
    std::fs::write(&key, "held").unwrap();
    let on = naming("ca", &ca, Some(true));
    let why = "its path is relative, and the folder that the program runs in is gone";

    let read = told_in(&on, &[(KEY, key.to_str().unwrap())], None).unwrap();
    let by_variable = told_in(&on, &[(KEY, "key")], None).unwrap_err();
    let by_code = told_in(&naming("ca", Path::new("ca.pem"), Some(true)), &[], None);

    let tls = read.tls().unwrap();
    assert_eq!((tls.ca(), tls.api_key_file()), (Some(&*ca), Some(&*key)));
    let said = |of: &str| format!("the file that {of} names cannot be read: {why}");
    assert_eq!(by_variable.said, said(KEY));
    assert_eq!(by_code.unwrap_err().said, said("`ca`"));
}
