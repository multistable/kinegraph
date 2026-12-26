// SPDX-License-Identifier: Apache-2.0
//! A digest, in the one form that deployments §1 writes: `sha256:` and then 64 hexadecimal digits, in lower case.
//!
//! A [`Digest`] is made by reading a text, which becomes one only where it is of that form, or from the 32 bytes of a SHA-256 hash, which it writes in that form, so whatever holds a `Digest` holds a digest as the page writes it. What it is the digest of, and working one out, are not here: the SHA-256 of a canonical form is the check's to make.

use std::fmt::{self, Write as _};
use std::str::FromStr;

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

/// The pattern that the schema states for a digest, beside its length, which closes what `$` leaves open in an engine where `$` matches before a last line feed. [`Digest::from_str`] reads the same form.
const WRITTEN_AS_A_DIGEST: &str = r"^sha256:[0-9a-f]{64}$";

/// A digest: the SHA-256 of a canonical form, written `sha256:` and then its 64 hexadecimal digits, in lower case (deployments §1). A revision is named by its digest, and a document and a manifest each have one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub struct Digest(#[schemars(pattern(WRITTEN_AS_A_DIGEST), length(equal = Digest::LENGTH))] String);

impl Digest {
    /// What a digest's text opens with: the name of its hash.
    const HASH: &str = "sha256:";

    /// How many hexadecimal digits follow, two for each of SHA-256's 32 bytes.
    const DIGITS: usize = 64;

    /// How many characters a digest's text holds: the hash's name and its digits.
    const LENGTH: usize = Self::HASH.len() + Self::DIGITS;

    /// Returns the digest of the 32 bytes of a SHA-256 hash: `sha256:`, then two lower-case
    /// hexadecimal digits for each byte, in order (deployments §1).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Digest;
    ///
    /// let digest = Digest::from_sha256([0xab; 32]);
    /// assert_eq!(digest.as_str(), format!("sha256:{}", "ab".repeat(32)));
    /// ```
    #[must_use]
    pub fn from_sha256(hash: [u8; 32]) -> Self {
        Self(format!("{}{}", Self::HASH, digits_of(hash)))
    }

    /// Returns the digest's text: as it was read, or as [`from_sha256`](Self::from_sha256) wrote it.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Digest;
    ///
    /// let written = format!("sha256:{}", "0123456789abcdef".repeat(4));
    /// let digest: Digest = written.parse()?;
    /// assert_eq!(digest.as_str(), written);
    /// assert!(written.to_uppercase().parse::<Digest>().is_err());
    /// # Ok::<(), kinegraph_graphs::NotADigest>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the digest's 64 lower-case hexadecimal digits, without the hash's name.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Digest;
    ///
    /// let digest = Digest::from_sha256([0xab; 32]);
    /// assert_eq!(digest.digits(), "ab".repeat(32));
    /// ```
    #[must_use]
    pub fn digits(&self) -> &str {
        self.0.strip_prefix(Self::HASH).unwrap_or(&self.0)
    }
}

/// Returns the 64 digits of the 32 bytes of a SHA-256 hash: two lower-case hexadecimal digits for each byte, in order, as a digest writes them after the hash's name ([`Digest::digits`]). It makes no [`Digest`]: the bytes may be the hash of any text.
///
/// # Examples
///
/// ```
/// use kinegraph_graphs::digits_of;
///
/// assert_eq!(digits_of([0x0f; 32]), "0f".repeat(32));
/// ```
#[must_use]
pub fn digits_of(hash: [u8; 32]) -> String {
    let mut digits = String::with_capacity(Digest::DIGITS);
    for byte in hash {
        // Writing into a `String` cannot fail.
        let _ = write!(digits, "{byte:02x}");
    }
    digits
}

impl FromStr for Digest {
    type Err = NotADigest;

    /// Reads a digest, and refuses a text that deployments §1 does not write: another hash's name, a digit that is no lower-case hexadecimal one, or another count of digits.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let written = (text.strip_prefix(Self::HASH)).is_some_and(|digits| {
            digits.len() == Self::DIGITS
                && digits
                    .bytes()
                    .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))
        });
        if written {
            Ok(Self(text.to_owned()))
        } else {
            Err(NotADigest)
        }
    }
}

impl fmt::Display for Digest {
    /// Writes the digest's text: as it was read, or as [`from_sha256`](Self::from_sha256) wrote it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Digest {
    /// Reads a digest as it is written, through [`Digest::from_str`], so a text that it refuses is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|NotADigest| D::Error::custom("not a digest"))
    }
}

/// A text that is not a digest, as deployments §1 writes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotADigest;
