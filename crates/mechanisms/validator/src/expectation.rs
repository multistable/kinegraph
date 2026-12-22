// SPDX-License-Identifier: Apache-2.0
//! What a keyword that a value does not meet expected, and the kind of value found where it is
//! not met, each said once, in words of our own: the one text that describes each wherever a
//! value is validated. A kind found is said in the words of its type.

use found::Found;
use serde_json::Value;

use crate::Unmet;

impl Unmet {
    /// Returns what the keyword expected at `at`, as one phrase: such as `an integer`, `a number
    /// of at least 1` or `no key of this name`. It says what the schema asks for, and never
    /// what the value holds. A keyword that it has no phrase of, or whose value the schema does
    /// not hold, as under a `$ref` to a draft's own schema, is said by its name. A keyword that a
    /// key does not meet is said of the object's keys: `an object whose every key is` the
    /// phrase, or `an object of no key` where the keyword takes no value.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_validator::Validator;
    /// use serde_json::json;
    ///
    /// let validator = Validator::new(&json!({"minimum": 1})).unwrap();
    /// let unmet = validator.unmet(&json!(0));
    /// assert_eq!(unmet[0].expectation(), "a number of at least 1");
    /// let keys = Validator::new(&json!({"propertyNames": {"maxLength": 1}})).unwrap();
    /// let unmet = keys.unmet(&json!({"ab": 1}));
    /// assert_eq!(unmet[0].expectation(), "an object whose every key is text of at most 1 character");
    /// ```
    #[must_use]
    pub fn expectation(&self) -> String {
        let said = self
            .expected
            .as_ref()
            .and_then(|expected| phrase(&self.keyword, expected));
        let said =
            said.unwrap_or_else(|| format!("what {} says", Value::from(self.keyword.as_str())));
        match (self.of_a_key, self.keyword.as_str()) {
            (false, _) => said,
            (true, "false") => "an object of no key".to_owned(),
            (true, _) => format!("an object whose every key is {said}"),
        }
    }

    /// Returns the kind of the value found at `at`, in the words that [`Unmet::expectation`]
    /// gives its type: `null`, `a boolean`, `a number`, `text`, `a list` or `an object`; none
    /// where no value stands there. It says what kind the value is, and never what it holds.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_validator::Validator;
    /// use serde_json::json;
    ///
    /// let validator = Validator::new(&json!({"required": ["id", "name"], "properties": {"id": {"type": "string"}}})).unwrap();
    /// let unmet = validator.unmet(&json!({"id": [1]}));
    /// let found: Vec<Option<&str>> = unmet.iter().map(|unmet| unmet.found_in_words()).collect();
    /// assert_eq!(found, [Some("a list"), None]);
    /// ```
    #[must_use]
    pub fn found_in_words(&self) -> Option<&'static str> {
        match self.found {
            Found::Null => word("null"),
            Found::Boolean => word("boolean"),
            Found::Number => word("number"),
            Found::String => word("string"),
            Found::Array => word("array"),
            Found::Object => word("object"),
            Found::Missing => None,
        }
    }
}

/// Returns the phrase of `keyword`, whose value in the schema is `expected`; none of a keyword
/// that has none, or whose value is not of the form that it takes.
fn phrase(keyword: &str, expected: &Value) -> Option<String> {
    let at_least = |what: &str| Some(format!("{what} of at least {expected}"));
    let at_most = |what: &str| Some(format!("{what} of at most {expected}"));
    match keyword {
        "type" => types(expected),
        "enum" => Some(format!("one of {expected}")),
        "const" => Some(format!("the value {expected}")),
        "required" => Some("this key, which is required".to_owned()),
        "dependentRequired" | "dependencies" => {
            Some("this key, which a key beside it requires".to_owned())
        }
        "additionalProperties" | "unevaluatedProperties" => Some("no key of this name".to_owned()),
        "false" => Some("no value".to_owned()),
        "minimum" => at_least("a number"),
        "maximum" => at_most("a number"),
        "exclusiveMinimum" => Some(format!("a number above {expected}")),
        "exclusiveMaximum" => Some(format!("a number below {expected}")),
        "multipleOf" => Some(format!("a multiple of {expected}")),
        "minLength" => Some(format!(
            "text of at least {}",
            counted(expected, "character")
        )),
        "maxLength" => Some(format!(
            "text of at most {}",
            counted(expected, "character")
        )),
        "pattern" => Some(format!("text in which the pattern {expected} is found")),
        "minItems" => Some(format!("a list of at least {}", counted(expected, "item"))),
        "maxItems" => Some(format!("a list of at most {}", counted(expected, "item"))),
        "uniqueItems" => Some("a list whose items all differ".to_owned()),
        "minProperties" => Some(format!(
            "an object of at least {}",
            counted(expected, "key")
        )),
        "maxProperties" => Some(format!("an object of at most {}", counted(expected, "key"))),
        "contains" => Some("a list with an item that the schema of \"contains\" takes".to_owned()),
        "minContains" => Some(format!(
            "a list of at least {} that the schema of \"contains\" takes",
            counted(expected, "item")
        )),
        "maxContains" => Some(format!(
            "a list of at most {} that the schema of \"contains\" takes",
            counted(expected, "item")
        )),
        "not" => Some("a value that the schema of \"not\" does not take".to_owned()),
        "anyOf" => Some("a value that a schema of \"anyOf\" takes".to_owned()),
        "oneOf" => Some("a value that exactly one schema of \"oneOf\" takes".to_owned()),
        "additionalItems" | "unevaluatedItems" => {
            Some("no item past those that the schema names".to_owned())
        }
        _ => None,
    }
}

/// Returns `expected`, a count, with `thing`: in the singular where it is one, as in `1 item`,
/// and in the plural otherwise, as in `2 items`.
fn counted(expected: &Value, thing: &str) -> String {
    if expected.as_u64() == Some(1) {
        format!("1 {thing}")
    } else {
        format!("{expected} {thing}s")
    }
}

/// Returns the phrase of `type`, whose value is `expected`: each type that it names, in our
/// words, joined by "or"; none where it names none.
fn types(expected: &Value) -> Option<String> {
    let named: Vec<&str> = match expected {
        Value::String(name) => vec![name.as_str()],
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => Vec::new(),
    };
    let words: Vec<&str> = named.into_iter().filter_map(word).collect();
    match words.as_slice() {
        [] => None,
        [one] => Some((*one).to_owned()),
        [before @ .., last] => Some(format!("{} or {last}", before.join(", "))),
    }
}

/// Returns JSON Schema's type `name` in our words (types §2.1); none of a name that is none.
fn word(name: &str) -> Option<&'static str> {
    match name {
        "null" => Some("null"),
        "boolean" => Some("a boolean"),
        "integer" => Some("an integer"),
        "number" => Some("a number"),
        "string" => Some("text"),
        "array" => Some("a list"),
        "object" => Some("an object"),
        _ => None,
    }
}
