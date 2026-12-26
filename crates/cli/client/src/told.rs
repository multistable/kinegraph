// SPDX-License-Identifier: Apache-2.0
//! What a leaf that asks a server is told, judged in the command line's order (command line §5, §6): the three variables of §6's table before `--help`, then `--server` among the leaf's own words, then the space, then the credential.
//!
//! An option wins over its variable, and a variable whose option is given is not read. A variable is read as the bytes that the system holds. `KINEGRAPH_SERVER` is refused where it writes no address, `KINEGRAPH_SPACE` where it writes no space's name, and the two variables of the credential where both are given, each as `invalid_variable`, in the order of §6's table. `--space` is refused where it writes no space's name, of principals §1's form, as `invalid_argument`, and a space that is not given as `no_space`. The credential is read once for an invocation, and one that is none is refused as `credential_unusable`.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::net::Ipv6Addr;
use std::path::PathBuf;

use access::Space;
use cli_runtime::{Expected, Place};
use exchange::{Address, DEVELOPMENT, Peer, Source, Unusable, credential};
use output::{
    CredentialSource, CredentialUnusable, CredentialWhy, InvalidArgument, InvalidVariable, Named,
    ProgramRefusal, ServerAsked, Source as Given, SpaceAsked,
};
use serde_json::{Map, Value};

/// How an address is written, said in each refusal of one. Its twin is the library's, in `crates/sdk/sdk/src/server/told.rs`; no row holds the sentence once, since it names the development address, which `output` cannot read, and the exchange holds no refusal's words.
const ADDRESS: &str = concat!(
    "`http://` or `https://`, a host, and a port where it is not the scheme's own, such as `",
    exchange::development!(),
    "`"
);

/// How a space's name is written, said in each refusal of one (principals §1).
const SPACE: &str = "a space's name: groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most";

/// The variable of the server's address.
const SERVER_VARIABLE: &str = "KINEGRAPH_SERVER";
/// The variable of the space.
const SPACE_VARIABLE: &str = "KINEGRAPH_SPACE";
/// The variable that holds the credential.
const CREDENTIAL: &str = "KINEGRAPH_CREDENTIAL";
/// The variable that names the file that holds the credential.
const CREDENTIAL_FILE: &str = "KINEGRAPH_CREDENTIAL_FILE";

/// What the three variables of command line §6 say, each judged, and none read whose option is given.
#[derive(Clone, Debug)]
pub struct Variables {
    /// The server that `KINEGRAPH_SERVER` names.
    server: Option<Address>,
    /// The space that `KINEGRAPH_SPACE` names.
    space: Option<Space>,
    /// Where the credential is read.
    credential: Option<Source>,
}

impl Variables {
    /// Returns what the variables of command line §6 among `variables` say, where `gives` says which options of the leaf its words give, by their members: `server` and `space`.
    ///
    /// # Errors
    ///
    /// `invalid_variable` of the first variable that is not understood, in the order of §6's table.
    pub fn judged(
        variables: &HashMap<OsString, OsString>,
        gives: impl Fn(&str) -> bool,
    ) -> Result<Self, ProgramRefusal> {
        let read = |name: &str| variables.get(OsStr::new(name));
        let invalid = |variable: &str, expected: &str| {
            ProgramRefusal::InvalidVariable(InvalidVariable {
                variable: variable.to_owned(),
                expected: expected.to_owned(),
            })
        };
        let server = match read(SERVER_VARIABLE).filter(|_| !gives("server")) {
            Some(text) => {
                let address = text.to_str().and_then(Address::parse);
                Some(address.ok_or_else(|| invalid(SERVER_VARIABLE, ADDRESS))?)
            }
            None => None,
        };
        let space = match read(SPACE_VARIABLE).filter(|_| !gives("space")) {
            Some(text) => {
                let space = text.to_str().and_then(|text| text.parse::<Space>().ok());
                Some(space.ok_or_else(|| invalid(SPACE_VARIABLE, SPACE))?)
            }
            None => None,
        };
        let credential = match (read(CREDENTIAL), read(CREDENTIAL_FILE)) {
            (Some(_), Some(_)) => {
                let expected = format!("no value where {CREDENTIAL} is set");
                return Err(invalid(CREDENTIAL_FILE, &expected));
            }
            (Some(text), None) => Some(Source::Given(text.clone())),
            (None, Some(named)) => Some(Source::File(PathBuf::from(named))),
            (None, None) => None,
        };
        Ok(Self {
            server,
            space,
            credential,
        })
    }
}

/// The two options of command line §6 that a leaf's words give, each judged in the order of the words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The server that `--server` names.
    pub server: Option<Address>,
    /// The space that `--space` names.
    pub space: Option<Space>,
}

impl Options {
    /// Returns the options that `args`, a leaf's arguments, give, and the rest of the arguments, which are the leaf's own.
    ///
    /// # Errors
    ///
    /// `invalid_argument` of `--server` where it writes no address, or of `--space` where it writes no space's name, which a reader that judged the words' forms refused before.
    pub fn taken(args: &Map<String, Value>) -> Result<(Self, Map<String, Value>), ProgramRefusal> {
        let mut options = Self::default();
        let mut rest = Map::new();
        for (member, value) in args {
            let text = value.as_str().unwrap_or_default();
            match options.take(member, text) {
                Some(taken) => taken?,
                None => {
                    rest.insert(member.clone(), value.clone());
                }
            }
        }
        Ok((options, rest))
    }

    /// Takes `value`, the value of the leaf's argument of `member`, where `member` is `server` or `space`, and returns whether it is one of the two: `None` where it is neither.
    ///
    /// # Errors
    ///
    /// `invalid_argument` of `--server` where it writes no address, or of `--space` where it writes no space's name.
    pub fn take(&mut self, member: &str, value: &str) -> Option<Result<(), ProgramRefusal>> {
        match member {
            "server" => Some(server_option(value).map(|address| self.server = Some(address))),
            "space" => Some(space_option(value).map(|space| self.space = Some(space))),
            _ => None,
        }
    }
}

/// Returns the value of the leaf's argument of `member` that `value` gives, where `member` is `server` or `space`, as the reader judges it as it reads its word: `None` where it is neither.
///
/// # Errors
///
/// What `--server` is to be, where `value` writes no address, or `--space`, where it writes no space's name.
#[must_use]
pub fn form(member: &str, value: &str) -> Option<Result<Value, Expected>> {
    let text = || Value::String(value.to_owned());
    match member {
        "server" => Some(
            Address::parse(value)
                .map(|_| text())
                .ok_or_else(|| Expected(ADDRESS.to_owned())),
        ),
        "space" => Some(
            value
                .parse::<Space>()
                .map(|_| text())
                .map_err(|_| Expected(SPACE.to_owned())),
        ),
        _ => None,
    }
}

/// Returns the space that `--space` names, where `value` writes a space's name.
///
/// # Errors
///
/// `invalid_argument` of `--space`, saying how a space's name is written.
fn space_option(value: &str) -> Result<Space, ProgramRefusal> {
    value.parse().map_err(|_| {
        ProgramRefusal::InvalidArgument(InvalidArgument {
            argument: "--space".to_owned(),
            expected: SPACE.to_owned(),
            valid: None,
        })
    })
}

/// Returns the address that `--server` gives, as `value` writes it.
///
/// # Errors
///
/// `invalid_argument` of `--server`, where `value` writes no address.
fn server_option(value: &str) -> Result<Address, ProgramRefusal> {
    Address::parse(value).ok_or_else(|| {
        ProgramRefusal::InvalidArgument(InvalidArgument {
            argument: "--server".to_owned(),
            expected: ADDRESS.to_owned(),
            valid: None,
        })
    })
}

/// The server that a leaf asks, about its space, with the credential that it presents: told once for an invocation.
pub struct Client {
    /// The server's address, with what verifies it where it is `https://`.
    pub(crate) peer: Peer,
    /// The space that the leaf asks about.
    pub(crate) space: Space,
    /// The credential to present, where one is given.
    pub(crate) credential: Option<String>,
    /// Where the leaf asks, as its line says it.
    place: Place,
}

impl fmt::Debug for Client {
    /// Writes the place that the leaf asks, and nothing of its credential.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Client")
            .field("place", &self.place)
            .finish_non_exhaustive()
    }
}

/// Why a client is not told: the refusal, and the place that the leaf was to ask, as far as it was judged.
#[derive(Clone, Debug, PartialEq)]
pub struct Untold {
    /// Where the leaf was to ask: the server, and, for a refusal of the credential, the space.
    pub place: Place,
    /// The refusal: `no_space` or `credential_unusable`.
    pub refusal: ProgramRefusal,
}

impl Client {
    /// Returns the client of a leaf that asks a server about a space, told the server and the space by `options`, the leaf's, where they give them, and otherwise by `judged`, the variables; `variables` are the process's, which name the certificates that verify an `https://` server.
    ///
    /// # Errors
    ///
    /// [`Untold`], boxed, with `no_space` where no space is given, and then `credential_unusable` where the credential is none.
    pub fn told(
        judged: Variables,
        options: Options,
        variables: &HashMap<OsString, OsString>,
    ) -> Result<Self, Box<Untold>> {
        let (address, source) = match (options.server, judged.server) {
            (Some(address), _) => (address, Given::Option),
            (None, Some(address)) => (address, Given::Variable),
            (None, None) => {
                let address = server_option(DEVELOPMENT).map_err(|refusal| {
                    Box::new(Untold {
                        place: Place::default(),
                        refusal,
                    })
                })?;
                (address, Given::Default)
            }
        };
        let mut place = Place {
            server: Some(ServerAsked {
                value: rewritten(&address),
                source,
            }),
            space: None,
        };
        let (space, named) = match (options.space, judged.space) {
            (Some(space), _) => (space, Named::Option),
            (None, Some(space)) => (space, Named::Variable),
            (None, None) => {
                let refusal = ProgramRefusal::NoSpace;
                return Err(Box::new(Untold { place, refusal }));
            }
        };
        place.space = Some(SpaceAsked {
            value: space.clone(),
            source: named,
        });
        let credential = match &judged.credential {
            Some(source) => match credential(source, access::LONGEST_CREDENTIAL) {
                Ok(read) => Some(read),
                Err(why) => {
                    let refusal = unusable(source, &why);
                    return Err(Box::new(Untold { place, refusal }));
                }
            },
            None => None,
        };
        Ok(Self {
            peer: Peer::new(address, variables),
            space,
            credential,
            place,
        })
    }

    /// Returns where the leaf asks: the server and the space, as its line says them.
    #[must_use]
    pub const fn place(&self) -> &Place {
        &self.place
    }

    /// Returns the words that a next action that asks the same server about the same space ends with: `--server` and the address as it was parsed, and `--space` and the space, each as one shell word (command line §6).
    #[must_use]
    pub fn asking(&self) -> String {
        let server = cli_runtime::shell_word(&rewritten(self.peer.address()));
        let space = cli_runtime::shell_word(self.space.as_str());
        format!(" --server {server} --space {space}")
    }
}

/// Returns `address` as it was parsed, written again (command line §2, §6): its scheme and its host in small letters, an IPv6 host in its shortest form, and its port where one is written, with no `/` after it.
pub(crate) fn rewritten(address: &Address) -> String {
    let host = address.host();
    let host = host
        .parse::<Ipv6Addr>()
        .map_or_else(|_| host.to_owned(), |ip| format!("[{ip}]"));
    let scheme = address.scheme();
    if address.writes_port() {
        format!("{scheme}://{host}:{}", address.port())
    } else {
        format!("{scheme}://{host}")
    }
}

/// Returns the refusal of a credential that `source` holds none of, by the word of `credential_unusable` for `why`.
fn unusable(source: &Source, why: &Unusable) -> ProgramRefusal {
    let source = match source {
        Source::Given(_) => CredentialSource::Variable,
        Source::File(_) => CredentialSource::File,
    };
    let why = match why {
        Unusable::Unreadable(_) | Unusable::NotUtf8 => CredentialWhy::Unreadable,
        Unusable::Empty => CredentialWhy::Empty,
        Unusable::TooLong => CredentialWhy::TooLong,
        Unusable::WhiteSpace => CredentialWhy::WhiteSpace,
        Unusable::ControlCharacter => CredentialWhy::ControlCharacter,
    };
    ProgramRefusal::CredentialUnusable(CredentialUnusable { source, why })
}
