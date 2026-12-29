// SPDX-License-Identifier: Apache-2.0
//! What a worker for the Temporal runner is told, and what refuses its start. Each that has a twin in `python/kinegraph/tests/sdk/temporal/test_told.py` bears its name.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use kinegraph_sdk_temporal::{Named, Of, Told};

use crate::given::{
    ADDRESS, CA, HOST_AND_PORT, KEY, NAMESPACE, SPACE, THERE, TLS, folder, of_argument,
    of_variable, there, told, variables,
};

/// What a text takes, as a refusal says it.
const TEXT: &str = "a text of one character or more";

/// What a queue's name takes, as a refusal says it.
const QUEUE: &str = "a queue's name: a text of one character or more that holds no `{` or `}` but in `{space}`, which stands for the job's space";

/// What a namespace of kinds takes, as a refusal says it.
const KINDS: &str =
    "a namespace of kinds: a lower-case letter, then lower-case letters, digits and `_`";

/// What a space takes, as a refusal says it.
const SPACE_NAME: &str = "a space's name: groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most";

/// Returns the queues' names of the namespaces given.
fn queues(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    (pairs.iter())
        .map(|(namespace, queue)| ((*namespace).to_owned(), (*queue).to_owned()))
        .collect()
}

/// Returns what the code names where it names [`THERE`] and gives `shop` the queue `queue`.
fn queued(queue: &str) -> Named {
    Named {
        queues: queues(&[("shop", queue)]),
        ..there()
    }
}

/// A worker told only Temporal's address takes each other row's default (settings §2).
///
/// Scenario: the address's variable alone is set, for a worker that carries kinds of `shop`.
///
/// Expected behavior:
/// - it works in the Temporal namespace `default`, speaks no TLS, and asks on the queue `shop`.
#[test]
fn each_row_has_its_default_where_nothing_is_told() {
    let read = told(&Named::default(), &[(ADDRESS, THERE)]).unwrap();

    assert_eq!(read.address(), THERE);
    assert_eq!(read.temporal_namespace(), "default");
    assert_eq!(read.tls(), None);
    assert_eq!(read.queues(), &BTreeSet::from(["shop".to_owned()]));
}

/// A worker reads each of the five rows from its variable.
///
/// Scenario: the five variables are set, the two files' to files that are there.
///
/// Expected behavior:
/// - it is told what each holds, each file by its path.
#[test]
fn each_row_is_read_from_its_variable() {
    let folder = folder("each-row");
    let (ca, key) = (folder.join("ca.pem"), folder.join("key"));
    std::fs::write(&ca, "held").unwrap();
    std::fs::write(&key, "held").unwrap();

    let read = told(
        &Named::default(),
        &[
            (ADDRESS, "t.example:7233"),
            (NAMESPACE, "prod"),
            (TLS, "true"),
            (CA, ca.to_str().unwrap()),
            (KEY, key.to_str().unwrap()),
        ],
    )
    .unwrap();

    assert_eq!(read.address(), "t.example:7233");
    assert_eq!(read.temporal_namespace(), "prod");
    let tls = read.tls().unwrap();
    assert_eq!((tls.ca(), tls.api_key_file()), (Some(&*ca), Some(&*key)));
}

/// What the code names wins over a row's variable, which is not read then.
///
/// Scenario: the code names all five rows, and each row's variable holds what the row does not take.
///
/// Expected behavior:
/// - the worker is told what the code names, and no variable refuses its start.
#[test]
fn what_the_code_names_wins_over_the_variable_which_is_then_not_read() {
    let folder = folder("code-wins");
    let (ca, key) = (folder.join("ca.pem"), folder.join("key"));
    std::fs::write(&ca, "held").unwrap();
    std::fs::write(&key, "held").unwrap();
    let named = Named {
        temporal_namespace: Some("prod".to_owned()),
        tls: Some(true),
        ca: Some(ca.clone()),
        api_key_file: Some(key.clone()),
        ..there()
    };

    let unread = [ADDRESS, NAMESPACE, TLS, CA, KEY].map(|variable| (variable, ""));
    let read = told(&named, &unread).unwrap();

    assert_eq!((read.address(), read.temporal_namespace()), (THERE, "prod"));
    let tls = read.tls().unwrap();
    assert_eq!((tls.ca(), tls.api_key_file()), (Some(&*ca), Some(&*key)));
}

/// With TLS on and no file of certificates, Temporal is verified by this machine's own.
///
/// Scenario: TLS is on, by its variable, and no file is told.
///
/// Expected behavior:
/// - the worker is told TLS, and no file in place of the machine's certificates.
#[test]
fn tls_without_a_file_of_certificates_verifies_by_this_machine_s_own() {
    let read = told(&Named::default(), &[(ADDRESS, THERE), (TLS, "true")]).unwrap();

    let tls = read.tls().unwrap();
    assert_eq!((tls.ca(), tls.api_key_file()), (None, None));
}

/// Each row's variable is refused where it holds what the row does not take.
///
/// Scenario: the Temporal namespace is empty, TLS is neither `true` nor `false`, a `true` in another case among them, or a file's path is empty.
///
/// Expected behavior:
/// - the start is refused as `invalid_variable`, naming the variable and what its row takes.
#[test]
fn each_other_row_refuses_a_variable_that_it_does_not_take() {
    for (variable, given, takes) in [
        (NAMESPACE, "", TEXT),
        (TLS, "yes", "`true` or `false`"),
        (TLS, "", "`true` or `false`"),
        (TLS, "True", "`true` or `false`"),
        (TLS, "TRUE", "`true` or `false`"),
        (CA, "", "a path"),
        (KEY, "", "a path"),
    ] {
        let pairs = [(ADDRESS, THERE), (variable, given)];
        let refused = told(&Named::default(), &pairs).unwrap_err();

        assert_eq!(refused.of, of_variable(variable, takes));
        assert_eq!(
            refused.said,
            format!("{variable} holds what it does not take: set it to {takes}, or unset it")
        );
    }
}

/// A worker told no address of Temporal does not start: the Temporal runner has none.
///
/// Scenario: neither the code nor the variable gives the address.
///
/// Expected behavior:
/// - the start is refused as `invalid_argument` of `address`, and its sentence names the argument and the variable.
#[test]
fn no_address_refuses_the_start_and_says_both_ways_of_giving_one() {
    let refused = told(&Named::default(), &[]).unwrap_err();

    assert_eq!(refused.of, of_argument("address", HOST_AND_PORT));
    assert_eq!(
        refused.said,
        format!(
            "no address of Temporal is told: name `address` where the worker is made, or set {ADDRESS} to {HOST_AND_PORT}"
        )
    );
}

/// What the code names is refused as `invalid_argument` where its row does not take it.
///
/// Scenario: the code names no host and port, or an IPv6 address with a zone, an empty Temporal namespace, a key of the queues that is no namespace of kinds, a queue's name with a brace but in `{space}`, or empty, or a space that is no space's name for a queue that holds `{space}`.
///
/// Expected behavior:
/// - the start is refused as `invalid_argument`, naming the argument and what it takes.
#[test]
fn what_the_code_names_that_its_row_does_not_take_refuses_the_start() {
    let address = |address: &str| Named {
        address: Some(address.to_owned()),
        ..Named::default()
    };
    let shouted = Named {
        queues: queues(&[("Shop", "q")]),
        ..there()
    };
    let empty = Named {
        temporal_namespace: Some(String::new()),
        ..there()
    };
    let spaced = Named {
        space: Some("a--b".to_owned()),
        ..queued("{space}")
    };
    for (named, argument, expected) in [
        (address("localhost"), "address", HOST_AND_PORT),
        (address("[fe80::1%eth0]:7233"), "address", HOST_AND_PORT),
        (empty, "temporal_namespace", TEXT),
        (shouted, "queues", KINDS),
        (queued("q{"), "queues", QUEUE),
        (queued("{spaces}"), "queues", QUEUE),
        (queued(""), "queues", QUEUE),
        (spaced, "space", SPACE_NAME),
    ] {
        let refused = told(&named, &[]).unwrap_err();

        assert_eq!(refused.of, of_argument(argument, expected));
        let said = match argument {
            "space" => format!("the space that the code names is no space's name: name {expected}"),
            argument => format!("`{argument}` is not what it takes: name {expected}"),
        };
        assert_eq!(refused.said, said);
    }
}

/// A refused variable is said before a refused argument, in the command line's order.
///
/// Scenario: the Temporal namespace's variable is empty, and the code names no host and port.
///
/// Expected behavior:
/// - the start is refused as `invalid_variable` of the namespace's variable.
#[test]
fn a_variable_refuses_the_start_before_what_the_code_names() {
    let named = Named {
        address: Some("localhost".to_owned()),
        ..Named::default()
    };

    let refused = told(&named, &[(NAMESPACE, "")]).unwrap_err();

    assert_eq!(refused.of, of_variable(NAMESPACE, TEXT));
}

/// Of several refusals, the one that comes first in the command line's order is said.
///
/// Scenario: TLS is on, a queue's name holds `{space}` and no space is told, and the code names a file of certificates that is not there; the code names a Temporal namespace, or an empty text for one; and the variable of the file of the API key names one that is not there, or is not set, or `KINEGRAPH_SPACE` holds no space's name beside it.
///
/// Expected behavior:
/// - with the file's variable, the start is refused as `invalid_variable` of it, before the code's file and before the code's empty text, and of `KINEGRAPH_SPACE` before it;
/// - without it, as `invalid_argument` of the code's file, before `no_space`.
#[test]
fn each_refusal_of_the_start_comes_in_the_command_line_s_order() {
    let gone = folder("in-order").join("gone");
    let key = [(KEY, gone.to_str().unwrap())];
    let both = [(KEY, gone.to_str().unwrap()), (SPACE, "Team")];
    let of_key = of_variable(KEY, "a file of the API key that this machine reads");
    let of_ca = of_argument("ca", "a file of certificates that this machine reads");
    for (namespace, pairs, of) in [
        ("prod", &key[..], &of_key),
        ("", &key[..], &of_key),
        ("", &both[..], &of_variable(SPACE, SPACE_NAME)),
        ("", &[], &of_argument("temporal_namespace", TEXT)),
        ("prod", &[], &of_ca),
    ] {
        let named = Named {
            temporal_namespace: Some(namespace.to_owned()),
            tls: Some(true),
            ca: Some(gone.clone()),
            ..queued("shop-{space}")
        };

        assert_eq!(&told(&named, pairs).unwrap_err().of, of);
    }
}

/// Of several variables refused, the first in the order of the rows is said, then the space's, then the first file that cannot be read.
///
/// Scenario: a queue's name holds `{space}`, and each of the five variables and `KINEGRAPH_SPACE` holds what it does not take; each is mended in turn, but that the variables of the two files then name files that are not there, which are made last, one after the other.
///
/// Expected behavior:
/// - each start is refused as `invalid_variable` of the first that is not mended: the address, the Temporal namespace, TLS, the file of certificates, the file of the API key, the space, and then the two files that are not there, the certificates' first;
/// - once all are mended, the worker starts.
#[test]
fn of_several_refused_variables_the_first_is_said() {
    let folder = folder("several");
    let [gone, ca, key] = ["gone", "ca.pem", "key"].map(|name| {
        let file = folder.join(name);
        file.to_str().unwrap().to_owned()
    });
    std::fs::write(&ca, "held").unwrap();
    std::fs::write(&key, "held").unwrap();
    let mended = [
        (ADDRESS, THERE),
        (NAMESPACE, "prod"),
        (TLS, "true"),
        (CA, &ca),
        (KEY, &key),
        (SPACE, "team"),
    ];
    let refused = [
        (ADDRESS, "localhost", HOST_AND_PORT),
        (NAMESPACE, "", TEXT),
        (TLS, "yes", "`true` or `false`"),
        (CA, "", "a path"),
        (KEY, "", "a path"),
        (SPACE, "Team", SPACE_NAME),
        (CA, &gone, "a file of certificates that this machine reads"),
        (KEY, &gone, "a file of the API key that this machine reads"),
    ];
    let named = Named {
        address: None,
        ..queued("shop-{space}")
    };
    // The variables with the first `count` refusals mended: of a variable that is refused twice, the first refusal that is left stands.
    let held = |count: usize| {
        let left = refused[count..].iter().rev();
        let pairs: Vec<_> = (mended.into_iter())
            .chain(left.map(|(variable, holds, _)| (*variable, *holds)))
            .collect();
        told(&named, &pairs)
    };

    for (count, (variable, _, takes)) in refused.iter().enumerate() {
        assert_eq!(held(count).unwrap_err().of, of_variable(variable, takes));
    }
    assert!(held(refused.len()).is_ok());
}

/// What the code names that does not fit is said before what is missing (command line §5).
///
/// Scenario: TLS is on, the code names a file of certificates that is not there, and no address is told.
///
/// Expected behavior:
/// - the start is refused as `invalid_argument` of the code's file, and not of the address.
#[test]
fn a_file_of_the_code_s_that_is_not_there_refuses_the_start_before_no_address() {
    let named = Named {
        tls: Some(true),
        ca: Some(folder("before-no-address").join("gone")),
        ..Named::default()
    };

    let refused = told(&named, &[]).unwrap_err();

    let takes = "a file of certificates that this machine reads";
    assert_eq!(refused.of, of_argument("ca", takes));
}

/// A worker told neither an address nor a space is refused for the address first.
///
/// Scenario: a queue's name holds `{space}`, and neither a space nor the address is told.
///
/// Expected behavior:
/// - the start is refused as `invalid_argument` of the address, before `no_space`.
#[test]
fn no_address_refuses_the_start_before_no_space() {
    let named = Named {
        address: None,
        ..queued("shop-{space}")
    };

    let refused = told(&named, &[]).unwrap_err();

    assert_eq!(refused.of, of_argument("address", HOST_AND_PORT));
}

/// Each namespace of the kinds carried has its own queue, or the one that the code names.
///
/// Scenario: the worker carries kinds of `shop`, `desk` and `till`; the code names `orders` for `shop`, `orders` for `till`, and a queue for `bank`, which it does not carry.
///
/// Expected behavior:
/// - the worker asks on `desk` and `orders`, each once, and says nothing of `bank`.
#[test]
fn each_namespace_has_its_queue_and_a_queue_is_asked_on_once() {
    let named = Named {
        queues: queues(&[("shop", "orders"), ("till", "orders"), ("bank", "b")]),
        ..there()
    };
    let carried = BTreeSet::from(["shop", "desk", "till"].map(str::to_owned));

    let read = Told::read(&named, &carried, &variables(&[]), &|| None).unwrap();

    let asked = BTreeSet::from(["desk", "orders"].map(str::to_owned));
    assert_eq!(read.queues(), &asked);
}

/// A queue's name that holds `{space}` holds the space that the worker is told there.
///
/// Scenario: the queue of `shop` is `shop-{space}`, and the space is told by its variable, or named by the code, which wins over a variable that holds no space's name.
///
/// Expected behavior:
/// - the worker asks on the queue with the space's name in it.
#[test]
fn a_queue_that_holds_the_space_is_named_for_the_space_told() {
    for (space, variable, queue) in [
        (None, "team-a", "shop-team-a"),
        (Some("team_b"), "Team", "shop-team_b"),
    ] {
        let named = Named {
            space: space.map(str::to_owned),
            ..queued("shop-{space}")
        };

        let read = told(&named, &[(SPACE, variable)]).unwrap();

        assert_eq!(read.queues(), &BTreeSet::from([queue.to_owned()]));
    }
}

/// A worker whose queue's name holds `{space}` does not start with no space's name.
///
/// Scenario: the queue of `shop` is `shop-{space}`, and `KINEGRAPH_SPACE` is not set, or holds what is no space's name, one of 64 characters, or nothing.
///
/// Expected behavior:
/// - with no space told, the start is refused as `no_space`, saying both ways of telling one;
/// - with another text, as `invalid_variable` of `KINEGRAPH_SPACE`.
#[test]
fn a_queue_that_holds_the_space_needs_a_space_s_name() {
    let named = queued("shop-{space}");

    let refused = told(&named, &[]).unwrap_err();
    assert_eq!(refused.of, Of::NoSpace);
    assert_eq!(
        refused.said,
        "no space is named, and a queue's name holds `{space}`: set KINEGRAPH_SPACE to the space whose jobs the worker takes, or name it where the worker is made"
    );

    for space in ["Team", &"a".repeat(64), ""] {
        let refused = told(&named, &[(SPACE, space)]).unwrap_err();

        assert_eq!(refused.of, of_variable(SPACE, SPACE_NAME), "{space}");
        assert_eq!(
            refused.said,
            format!("KINEGRAPH_SPACE holds no space's name: set it to {SPACE_NAME}")
        );
    }
}

/// Where no queue's name holds `{space}`, nothing of the space is read.
///
/// Scenario: the queue of `shop` is its own name, `KINEGRAPH_SPACE` holds no space's name, and the code names none, or what is no space's name.
///
/// Expected behavior:
/// - the start is not refused, and the worker asks on `shop`.
#[test]
fn the_space_is_not_read_where_no_queue_holds_it() {
    for space in [None, Some("a--b".to_owned())] {
        let named = Named { space, ..there() };

        let read = told(&named, &[(SPACE, "Team")]).unwrap();

        assert_eq!(read.queues(), &BTreeSet::from(["shop".to_owned()]));
    }
}

/// A path that the code names is taken as a path, whatever its text.
///
/// Scenario: TLS is on, and the code names an empty path as the file of certificates.
///
/// Expected behavior:
/// - the start is refused as `invalid_argument` of `ca`, since an empty path names no file.
#[test]
fn an_empty_path_that_the_code_names_is_refused() {
    let named = Named {
        tls: Some(true),
        ca: Some(PathBuf::new()),
        ..there()
    };

    let refused = told(&named, &[]).unwrap_err();

    assert_eq!(
        refused.said,
        "the file that `ca` names cannot be read: it names a folder, not a file"
    );
}
