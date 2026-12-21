// SPDX-License-Identifier: Apache-2.0
//! What a setting takes: how its value is read from the text of a variable or an option, and from the file.

use std::net::SocketAddr;
use std::path::PathBuf;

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
