// SPDX-License-Identifier: Apache-2.0
//! The signatures of `JSONata`'s functions that an expression may name, stated once.

use std::sync::LazyLock;

use crate::signature::Signature;

/// Each function of `JSONata`'s that an expression may name, without `$`, with its
/// signature as `JSONata`'s reference writes it, sorted by name. The functions that an
/// expression may not name are not here.
const TABLE: [(&str, &str); 60] = [
    ("abs", "<n-:n>"),
    ("append", "<xx:a>"),
    ("assert", "<bs?:x>"),
    ("average", "<a<n>:n>"),
    ("base64decode", "<s-:s>"),
    ("base64encode", "<s-:s>"),
    ("boolean", "<x-:b>"),
    ("ceil", "<n-:n>"),
    ("clone", "<(oa)-:o>"),
    ("contains", "<s-(sf):b>"),
    ("count", "<a:n>"),
    ("decodeUrl", "<s-:s>"),
    ("decodeUrlComponent", "<s-:s>"),
    ("distinct", "<x:x>"),
    ("each", "<o-f:a>"),
    ("encodeUrl", "<s-:s>"),
    ("encodeUrlComponent", "<s-:s>"),
    ("error", "<s?:x>"),
    ("exists", "<x:b>"),
    ("filter", "<af>"),
    ("floor", "<n-:n>"),
    ("formatBase", "<n-n?:s>"),
    ("formatInteger", "<n-s:s>"),
    ("formatNumber", "<n-so?:s>"),
    ("fromMillis", "<n-s?s?:s>"),
    ("join", "<a<s>s?:s>"),
    ("keys", "<x-:a<s>>"),
    ("length", "<s-:n>"),
    ("lookup", "<x-s:x>"),
    ("lowercase", "<s-:s>"),
    ("map", "<af>"),
    ("match", "<s-f<s:o>n?:a<o>>"),
    ("max", "<a<n>:n>"),
    ("merge", "<a<o>:o>"),
    ("min", "<a<n>:n>"),
    ("not", "<x-:b>"),
    ("number", "<(nsb)-:n>"),
    ("pad", "<s-ns?:s>"),
    ("parseInteger", "<s-s:n>"),
    ("power", "<n-n:n>"),
    ("reduce", "<afj?:j>"),
    ("replace", "<s-(sf)(sf)n?:s>"),
    ("reverse", "<a:a>"),
    ("round", "<n-n?:n>"),
    ("sift", "<o-f?:o>"),
    ("single", "<af?>"),
    ("sort", "<af?:a>"),
    ("split", "<s-(sf)n?:a<s>>"),
    ("spread", "<x-:a<o>>"),
    ("sqrt", "<n-:n>"),
    ("string", "<x-b?:s>"),
    ("substring", "<s-nn?:s>"),
    ("substringAfter", "<s-s:s>"),
    ("substringBefore", "<s-s:s>"),
    ("sum", "<a<n>:n>"),
    ("toMillis", "<s-s?:n>"),
    ("trim", "<s-:s>"),
    ("type", "<x:s>"),
    ("uppercase", "<s-:s>"),
    ("zip", "<a+>"),
];

/// The signatures of [`TABLE`], each read once.
static SIGNATURES: LazyLock<Vec<Signature>> = LazyLock::new(|| {
    TABLE
        .iter()
        .filter_map(|&(name, text)| Signature::parse(name, text))
        .collect()
});

impl Signature {
    /// Returns the signature of each of `JSONata`'s functions that an expression may name,
    /// sorted by name.
    #[must_use]
    pub fn all() -> &'static [Self] {
        &SIGNATURES
    }

    /// Returns the signature of the function `name`, written without `$`, where an
    /// expression may name it.
    #[must_use]
    pub fn of(name: &str) -> Option<&'static Self> {
        let all = Self::all();
        all.binary_search_by(|signature| signature.name().cmp(name))
            .ok()
            .and_then(|at| all.get(at))
    }
}
