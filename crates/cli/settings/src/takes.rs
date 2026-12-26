// SPDX-License-Identifier: Apache-2.0
//! What a setting takes: how its value is read from the text of a variable or an option, and from the file.

use std::net::SocketAddr;
use std::path::PathBuf;

use runs::ServerRunner;

use crate::Mode;

/// The value of a setting that may be given as a text.
pub(crate) trait Takes: Sized {
    /// What the setting takes, as a refusal's change says it.
    const TAKES: &'static str;

    /// Returns the value that `text` writes, or none where it writes none that the setting takes.
    fn text(text: &str) -> Option<Self>;

    /// Returns the value that the file writes, or none where it writes none that the setting takes: by default, a text that [`Takes::text`] reads.
    fn written(value: &toml::Value) -> Option<Self> {
        value.as_str().and_then(Self::text)
    }
}

impl Takes for Mode {
    const TAKES: &'static str = "`development` or `production`";

    fn text(text: &str) -> Option<Self> {
        match text {
            "development" => Some(Self::Development),
            "production" => Some(Self::Production),
            _ => None,
        }
    }
}

impl Takes for SocketAddr {
    const TAKES: &'static str = "an IP address and a port, as `127.0.0.1:5463` or `[::1]:5463`";

    fn text(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Takes for PathBuf {
    const TAKES: &'static str = "a path";

    fn text(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| Self::from(text))
    }
}

impl Takes for String {
    const TAKES: &'static str = "a text of one character or more";

    fn text(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| text.to_owned())
    }
}

impl Takes for bool {
    const TAKES: &'static str = "`true` or `false`";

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
    const TAKES: &'static str = "`local` or `temporal`";

    fn text(text: &str) -> Option<Self> {
        Self::named(text)
    }
}
