// SPDX-License-Identifier: Apache-2.0
//! What each setting takes (settings §2), in each layer that may give it, and as the schema of the file says it.

mod schema;

use kinegraph_settings::{Address, Layer};

use crate::given::{named, refused, settings};

/// What `--listen` and its variable take, as a refusal says it.
const LISTEN: &str = "an IP address and a port, as `127.0.0.1:5463` or `[::1]:5463`";

/// A value that its setting does not take is refused in each layer that gives it and is read, with the change that the layer needs, even where a later layer gives one that it takes; a variable whose option is given is not read (command line §6).
///
/// Scenario: `mode` is given `1` by the file and `dev` by its variable, then `Production` by its option alone; `listen` is given `localhost:5463` by the file, `5463` by its variable and `127.0.0.1` by its option; then a good value by its option, with the bad one by its variable.
///
/// Expected behavior:
/// - `mode`: refusals from the file and the variable, in that order, then one from the option, each with its change;
/// - `listen`: refusals from the file and the option, and none from the variable, which is not read;
/// - the good option with the bad variable is read: `listen` is the option's.
#[test]
fn a_value_that_its_setting_does_not_take_is_refused_in_each_layer() {
    let mode = settings(Some("mode = 1"), &[], &[("KINEGRAPH_MODE", "dev")]);
    let mode_option = settings(None, &[("--mode", "Production")], &[]);
    let listen = settings(
        Some(r#"listen = "localhost:5463""#),
        &[("--listen", "127.0.0.1")],
        &[("KINEGRAPH_LISTEN", "5463")],
    );
    let under = settings(
        None,
        &[("--listen", "127.0.0.1:5463")],
        &[("KINEGRAPH_LISTEN", "5463")],
    );

    let takes = "`development` or `production`";
    assert_eq!(
        refused(mode),
        [
            (
                "mode",
                Layer::File,
                format!("Write `mode` in the file as {takes}.")
            ),
            (
                "mode",
                Layer::Variable,
                format!("Set `KINEGRAPH_MODE` to {takes}, or unset it.")
            ),
        ]
        .map(|(setting, layer, change)| (setting.to_owned(), layer, change))
    );
    assert_eq!(
        refused(mode_option),
        [(
            "mode".to_owned(),
            Layer::Option,
            format!("Give `--mode` {takes}.")
        )]
    );
    assert_eq!(
        refused(listen),
        [
            (
                "listen",
                Layer::File,
                format!("Write `listen` in the file as {LISTEN}.")
            ),
            (
                "listen",
                Layer::Option,
                format!("Give `--listen` {LISTEN}.")
            ),
        ]
        .map(|(setting, layer, change)| (setting.to_owned(), layer, change))
    );
    assert_eq!(under.unwrap().listen().to_string(), "127.0.0.1:5463");
}

/// The server's own address is `https://` or `http://`, a host, and a port where it is not the scheme's own, with nothing after it (settings §2).
///
/// Scenario: `KINEGRAPH_ADDRESS` is given each of six addresses of that form, and then each of twenty that are not: with no scheme or another, with no host or a bad one, with a path, a query, a user or a fragment, with the scheme's own port, with a port of 0 or 65536, with a leading zero or a sign, with no port after its colon, and an IPv6 address unclosed, with a zone, or with a port and no colon.
///
/// Expected behavior:
/// - each of the six is the server's own address, as it was written;
/// - each of the twenty is refused, from the variable.
#[test]
fn an_address_is_a_scheme_a_host_and_a_port() {
    let admitted = [
        "https://kinegraph.example.com",
        "http://127.0.0.1:5463",
        "http://localhost:8080",
        "https://[::1]:8443",
        "http://[::1]",
        "https://a-b.c1.example",
    ];
    let refused = [
        "kinegraph.example.com",
        "ftp://kinegraph.example.com",
        "HTTPS://kinegraph.example.com",
        "https://",
        "https://-kinegraph.example.com",
        "https://kinegraph..example.com",
        "https://kinegraph.example.com/",
        "https://kinegraph.example.com?a=b",
        "https://ci@kinegraph.example.com",
        "https://kinegraph.example.com#top",
        "https://kinegraph.example.com:443",
        "http://kinegraph.example.com:80",
        "https://kinegraph.example.com:0",
        "https://kinegraph.example.com:65536",
        "https://kinegraph.example.com:08443",
        "https://kinegraph.example.com:+8443",
        "https://kinegraph.example.com:",
        "https://[::1",
        "https://[::1]8443",
        "https://[fe80::1%25en0]",
    ];

    for address in admitted {
        let settings = settings(None, &[], &[("KINEGRAPH_ADDRESS", address)]);

        let written = settings
            .as_ref()
            .ok()
            .and_then(|settings| settings.address());
        assert_eq!(written.map(Address::as_str), Some(address), "{settings:?}");
    }
    for address in refused {
        let read = settings(None, &[], &[("KINEGRAPH_ADDRESS", address)]);

        assert_eq!(
            named(read),
            [("address".to_owned(), Layer::Variable)],
            "{address}"
        );
    }
}
