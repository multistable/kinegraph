// SPDX-License-Identifier: Apache-2.0
//! The program's version as Python spells it, which the release spells so for the library's wheel: `1.2.3` stays, and a pre-release `1.2.3-alpha.0`, `-beta.N` or `-rc.N` is `1.2.3a0`, `1.2.3bN` or `1.2.3rcN`.

/// The words of a pre-release, each with how Python spells it.
const PRE: [(&str, &str); 3] = [("-alpha.", "a"), ("-beta.", "b"), ("-rc.", "rc")];

/// Returns `version`, the program's version, as Python spells it; a version of no pre-release, or of one that is none of the three, as it is.
pub(crate) fn python(version: &str) -> String {
    PRE.iter()
        .find_map(|(word, spelt)| {
            version
                .split_once(word)
                .map(|(release, number)| format!("{release}{spelt}{number}"))
        })
        .unwrap_or_else(|| version.to_owned())
}

#[cfg(test)]
mod tests {
    use super::python;

    /// A version is spelt for Python as the release spells it for the wheel: a release as it is, and each word of a pre-release by its letters, the number after them.
    ///
    /// Scenario: `1.2.3`, `0.1.0-alpha.0`, `2.0.0-beta.12` and `1.0.0-rc.3` are spelt.
    ///
    /// Expected behavior:
    /// - they are `1.2.3`, `0.1.0a0`, `2.0.0b12` and `1.0.0rc3`.
    #[test]
    fn a_version_is_spelt_for_python_as_the_release_spells_it() {
        let spelt = ["1.2.3", "0.1.0-alpha.0", "2.0.0-beta.12", "1.0.0-rc.3"].map(python);

        assert_eq!(spelt, ["1.2.3", "0.1.0a0", "2.0.0b12", "1.0.0rc3"]);
    }
}
