// SPDX-License-Identifier: Apache-2.0
//! What a setting takes: how its value is read from the text of a variable or an option, and from the file, and the keywords by which the schema of the file says it.

pub(crate) mod schema;

use std::net::SocketAddr;
use std::path::PathBuf;

use runs::{RUNNER_WORD, ServerRunner};
use serde_json::{Value, json};

use crate::Mode;

/// The pattern, with no anchors, that holds a host: a name or an IPv4 address, or an IPv6 address in brackets.
pub(crate) const HOST: &str = r"([A-Za-z0-9-]+(\.[A-Za-z0-9-]+)*|\[[0-9A-Fa-f:.]+\])";

/// The pattern, with no anchors, that holds a port, in digits with no leading zero.
pub(crate) const PORT: &str = "[1-9][0-9]{0,4}";

/// The value of a setting that may be given as a text.
pub(crate) trait Takes: Sized {
    /// What the setting takes, as a refusal's change says it.
    const TAKES: &'static str;

    /// Returns the keywords of JSON Schema that hold a value that the file writes. They refuse none that [`Takes::written`] takes, and may take one that it refuses, since a form such as a host's name is longer to say than a pattern should be.
    fn schema() -> Value;

    /// Returns the value that `text` writes, or none where it writes none that the setting takes.
    fn text(text: &str) -> Option<Self>;

    /// Returns the value that the file writes, or none where it writes none that the setting takes: by default, a text that [`Takes::text`] reads.
    fn written(value: &toml::Value) -> Option<Self> {
        value.as_str().and_then(Self::text)
    }
}

impl Takes for Mode {
    const TAKES: &'static str = "`development` or `production`";

    fn schema() -> Value {
        json!({"enum": Self::ALL.map(Self::name)})
    }

    fn text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == text)
    }
}

impl Takes for SocketAddr {
    const TAKES: &'static str = "an IP address and a port, as `127.0.0.1:5463` or `[::1]:5463`";

    fn schema() -> Value {
        json!({"type": "string", "pattern": r"^([0-9.]+|\[[0-9A-Fa-f:.]+(%[0-9]+)?\]):[0-9]+$"})
    }

    fn text(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Takes for PathBuf {
    const TAKES: &'static str = reach::PATH;

    fn schema() -> Value {
        String::schema()
    }

    fn text(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| Self::from(text))
    }
}

impl Takes for String {
    const TAKES: &'static str = reach::TEXT;

    fn schema() -> Value {
        json!({"type": "string", "minLength": 1})
    }

    fn text(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| text.to_owned())
    }
}

impl Takes for bool {
    const TAKES: &'static str = reach::BOOLEAN;

    fn schema() -> Value {
        json!({"type": "boolean"})
    }

    fn text(text: &str) -> Option<Self> {
        match text {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    /// Returns the boolean that the file writes: `true` or `false`, and not a text, since the file is read strictly.
    fn written(value: &toml::Value) -> Option<Self> {
        value.as_bool()
    }
}

impl Takes for ServerRunner {
    const TAKES: &'static str = RUNNER_WORD;

    fn schema() -> Value {
        json!({"enum": Self::ALL.map(Self::name)})
    }

    fn text(text: &str) -> Option<Self> {
        Self::named(text)
    }
}
