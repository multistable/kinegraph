// SPDX-License-Identifier: Apache-2.0
//! The line as it is printed and read: its escapes and its bounds against command line §10, its version against §3, a reason's name against §2, and a result of `null` told from none.

use kinegraph_output::{
    Line, LineReason, NotALine, ProblemRead, ProgramRefusal, Ran, Reason, Refused, Said,
    UnknownLeaf, Unwritten, written_json,
};
use serde_json::{Map, Value, json};

use crate::line::aids::describe;
use crate::problems::{NOT_YET, gone, texts_of_at_most_four_characters, written as problem};
use crate::schemas::validator_at;

/// The page that states the line, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Returns a result's line whose result is `result`, with `args` as what the leaf ran with.
fn result(args: Map<String, Value>, result: Value) -> Line {
    let ran = Ran {
        args,
        result,
        result_cut: false,
        untrusted: false,
    };
    Line::new("kinegraph".to_owned(), Said::Result(ran), vec![describe()]).unwrap()
}

/// Returns a refusal's line of `unknown_leaf`, whose words are `words`.
fn refusal(words: &str) -> Line {
    let refused = Refused::from(&ProgramRefusal::UnknownLeaf(UnknownLeaf {
        words: words.to_owned(),
    }));
    Line::new(
        "kinegraph".to_owned(),
        Said::Refusal(refused),
        vec![describe()],
    )
    .unwrap()
}

/// Returns the characters that item 2 of §10 of `page` names to be written as their escapes, beyond those that JSON asks, each from its `U+` code: alone, or as a range with `to`; or none where the page has no such item.
fn named(page: &str) -> Option<Vec<char>> {
    let start = page.find("So are those that could end a line")?;
    let item = page.get(start..)?.lines().next()?;
    let words: Vec<&str> = item
        .split([' ', ',', '.'])
        .filter(|word| !word.is_empty())
        .collect();
    let mut named = Vec::new();
    let mut index = 0;
    while let Some(word) = words.get(index) {
        if let Some(first) = code(word) {
            let last = if words.get(index + 1) == Some(&"to") {
                index += 2;
                code(words.get(index)?)?
            } else {
                first
            };
            named.extend((first..=last).filter_map(char::from_u32));
        }
        index += 1;
    }
    Some(named)
}

/// Returns the code that a word `U+XXXX` names, or none.
fn code(word: &str) -> Option<u32> {
    u32::from_str_radix(word.strip_prefix("U+")?, 16).ok()
}

/// Each character that §10 names is written as `\u` and four lower-case hexadecimal digits, in a value and in a key alike, and the characters beside them are written as they are.
///
/// Scenario: the characters of item 2 of `docs/spec/cli.md` §10 are read from the page; a line is written whose args hold each in a value and in a key; then one with the neighbours of the ranges; then the page is planted with a range more.
///
/// Expected behavior:
/// - the page names 47 characters;
/// - the line holds each as its escape and never as itself, and reads back as it was written;
/// - U+007E, U+00A0, U+2027, U+202F and U+206A are written as themselves;
/// - the planted page names more.
#[test]
fn each_character_of_section_10_is_escaped() {
    let characters = named(CLI).unwrap();
    assert_eq!(characters.len(), 47);

    for character in &characters {
        let text = format!("a{character}b");
        let args = Map::from_iter([(text.clone(), json!(text))]);
        let line = result(args, json!({}));
        let written = line.text().unwrap();
        let escape = format!("\\u{:04x}", u32::from(*character));
        assert_eq!(written.matches(&escape).count(), 2, "{escape}");
        assert!(!written.contains(*character), "{escape}");
        assert_eq!(Line::read(&written), Ok(line));
    }
    for character in ['\u{7e}', '\u{a0}', '\u{2027}', '\u{202f}', '\u{206a}'] {
        let line = result(Map::new(), json!(character.to_string()));
        assert!(line.text().unwrap().contains(character), "{character:?}");
    }
    let planted = CLI.replacen("U+2028, U+2029", "U+2028, U+2029, U+FFF9 to U+FFFB", 1);
    assert_ne!(named(&planted), Some(characters));
}

/// Returns the two bounds that item 4 of §10 of `page` gives, a refusal's and a result's, in bytes; or none where the page has no such item.
fn bounds(page: &str) -> Option<(usize, usize)> {
    let start = page.find("**A refusal's line is ")?;
    let item = page.get(start..)?.lines().next()?;
    let numbers: Vec<usize> = item
        .split(|character: char| !character.is_ascii_digit() && character != ',')
        .filter(|word| word.chars().any(|character| character.is_ascii_digit()))
        .filter_map(|word| word.trim_matches(',').replace(',', "").parse().ok())
        .collect();
    match numbers.as_slice() {
        [refusal, result, ..] => Some((*refusal, *result)),
        _ => None,
    }
}

/// The bounds of a line are the page's: a refusal's line at its bound is written and one a byte past it is not, and so for a result's.
///
/// Scenario: the bounds are read from item 4 of `docs/spec/cli.md` §10; a refusal's line and a result's line are padded to their bounds exactly and to one byte more, and written; then the page is planted with another bound.
///
/// Expected behavior:
/// - the page's bounds are the type's, 4,096 and 8,192;
/// - each line at its bound is written, of exactly that many bytes, its line feed the last;
/// - each line a byte past it is not, and says how long it would be;
/// - the planted page's bounds differ.
#[test]
fn the_bounds_are_the_pages() {
    assert_eq!(bounds(CLI), Some((Line::REFUSAL_BYTES, Line::RESULT_BYTES)));
    assert_eq!((Line::REFUSAL_BYTES, Line::RESULT_BYTES), (4_096, 8_192));

    let padded = |make: &dyn Fn(&str) -> Line, bound: usize| {
        let empty = make("").text().unwrap().len();
        let at = make(&"x".repeat(bound - empty));
        let past = make(&"x".repeat(bound - empty + 1));
        (at, past)
    };
    let as_result = |text: &str| result(Map::new(), json!(text));
    for (make, bound) in [
        (&refusal as &dyn Fn(&str) -> Line, Line::REFUSAL_BYTES),
        (&as_result as &dyn Fn(&str) -> Line, Line::RESULT_BYTES),
    ] {
        let (at, past) = padded(make, bound);
        let written = at.text().unwrap();
        assert_eq!(written.len(), bound);
        assert_eq!(written.matches('\n').count(), 1);
        assert!(written.ends_with('\n'));
        assert_eq!(
            past.text(),
            Err(Unwritten::PastBound {
                bytes: bound + 1,
                bound
            })
        );
    }
    let planted = CLI.replacen("and a result's line 8,192", "and a result's line 16,384", 1);
    assert_ne!(planted, CLI);
    assert_ne!(bounds(&planted), bounds(CLI));
}

/// A line nests no deeper than anything that is read: one at the bound is written and read, and one a level deeper is neither.
///
/// Scenario: a result's line whose result is a list nested 255 deep, which with the line's own object is 256, the bound, is written and read; then one nested 256 deep is written, and the text of the first with its result nested a level deeper is read.
///
/// Expected behavior:
/// - the line at the bound is written, and read back as it was;
/// - the line a level deeper is not written, as too deep, and its text is refused as no JSON.
#[test]
fn a_line_nests_no_deeper_than_what_is_read() {
    let nested = |depth: usize| (0..depth).fold(json!(1), |inner, _| json!([inner]));
    let at_the_bound = result(Map::new(), nested(nesting::DEEPEST - 1));

    let text = at_the_bound.text().unwrap();
    let deeper = text.replacen("\"result\":", "\"result\":[", 1).replacen(
        ",\"next_actions\"",
        "],\"next_actions\"",
        1,
    );

    assert_eq!(Line::read(&text), Ok(at_the_bound));
    assert_eq!(
        result(Map::new(), nested(nesting::DEEPEST)).text(),
        Err(Unwritten::TooDeep)
    );
    assert_eq!(Line::read(&deeper), Err(NotALine::NotJson));
}

/// A line of a version that the reader does not know is refused unread, and a field that it does not know is read past.
///
/// Scenario: a written refusal's line is read as it is, with `format_version` 2, `1.0`, `"1"` and none, each with a field of another form beside it, and with two fields that no version names, and a reason that this build does not know.
///
/// Expected behavior:
/// - the line reads back as it was written;
/// - each other version is refused as another version, never as malformed;
/// - the fields that no version names are read past, and the later build's reason is kept by its name;
/// - a text that is not one JSON object is refused as no JSON, and a result with a `fix` as malformed.
#[test]
fn a_line_of_another_version_is_refused_unread() {
    let line = refusal("chek");
    let written = line.text().unwrap();
    let value: Value = serde_json::from_str(&written).unwrap();
    assert_eq!(Line::read(&written), Ok(line));

    for version in [json!(2), json!(1.0), json!("1"), Value::Null] {
        let mut other = value.clone();
        other["format_version"] = version;
        other["ok"] = json!("perhaps");
        assert_eq!(
            Line::read(&other.to_string()),
            Err(NotALine::OtherVersion),
            "{other}"
        );
    }
    let mut later = value;
    later["trace"] = json!({"id": "t1"});
    later["error"]["hint"] = json!("read past");
    later["error"]["reason"] = json!("leaf_retired");
    let read = Line::read(&later.to_string()).unwrap();
    let Said::Refusal(refused) = read.said() else {
        panic!("a refusal is read as a refusal");
    };
    assert_eq!(refused.error.reason().name(), "leaf_retired");

    assert_eq!(Line::read("[1]\n"), Err(NotALine::NotJson));
    let mut both =
        serde_json::from_str::<Value>(&result(Map::new(), json!(1)).text().unwrap()).unwrap();
    both["fix"] = json!("Do it again.");
    assert_eq!(Line::read(&both.to_string()), Err(NotALine::Malformed));
}

/// The reader refuses a refusal of a reason that this build knows whose code or `answers` is not the reason's, since no build of version 1 writes it; a reason that it does not know is read as it is.
///
/// Scenario: a written refusal of `unknown_leaf` is read with its `code` `transient`, with its `answers` `server`, and with no `answers`; then with the reason `leaf_retired`, which this build does not know, and each of the same three.
///
/// Expected behavior:
/// - each of the first three is refused as malformed;
/// - each of the last three is read, with the code and the `answers` that it holds.
#[test]
fn a_known_reason_with_another_code_or_answers_is_refused() {
    let value: Value = serde_json::from_str(&refusal("chek").text().unwrap()).unwrap();
    let faults = [
        ("code", Some(json!("transient"))),
        ("answers", Some(json!("server"))),
        ("answers", None),
    ];
    let planted = |line: &Value, member: &str, to: &Option<Value>| {
        let mut line = line.clone();
        let error = line["error"].as_object_mut().unwrap();
        match to {
            Some(to) => error.insert(member.to_owned(), to.clone()),
            None => error.remove(member),
        };
        line.to_string()
    };
    let mut later = value.clone();
    later["error"]["reason"] = json!("leaf_retired");

    for (member, to) in &faults {
        assert_eq!(
            Line::read(&planted(&value, member, to)),
            Err(NotALine::Malformed),
            "{member}"
        );
        assert!(Line::read(&planted(&later, member, to)).is_ok(), "{member}");
    }
}

/// A reason's name is read exactly where the line's schema takes it: a text that is no reason's name is no reason that a reader does not know, and the line that holds it is not of the form of §2.
///
/// Scenario: every text of at most four characters, each of `a`, `z`, `_`, `A`, `1`, `-` and `é`, is put as the reason of a written refusal of `unknown_leaf`, and the line is read and judged by `contracts/schemas/line.v1.json`.
///
/// Expected behavior:
/// - no text is a reason that this build knows, so none is refused for its code or its `answers`;
/// - each line is read exactly where the schema has no complaint of it;
/// - each line that is not read is refused as malformed.
#[test]
fn a_reasons_name_is_read_exactly_where_the_lines_schema_takes_it() {
    let texts = texts_of_at_most_four_characters();
    let value: Value = serde_json::from_str(&refusal("chek").text().unwrap()).unwrap();

    let schema = validator_at("contracts/schemas/line.v1.json").unwrap();
    for text in texts {
        assert!(
            matches!(LineReason::named(&text), LineReason::Later(_)),
            "{text}"
        );
        let mut line = value.clone();
        line["error"]["reason"] = json!(text);
        let read = Line::read(&line.to_string());
        assert_eq!(read.is_ok(), schema.is_valid(&line), "{line}");
        if let Err(not_read) = read {
            assert_eq!(not_read, NotALine::Malformed, "{line}");
        }
    }
}

/// Every problem that the problem's reader takes is carried into a line that the line's reader reads back as it was written.
///
/// Scenario: a problem of every reason of which one can be made, and one of a reason that no build knows, are read as a client reads them, carried into a refusal's line, written, and read.
///
/// Expected behavior:
/// - each line reads back as the line that was written.
#[test]
fn every_carried_problem_reads_back() {
    let gone = gone();
    let problems: Vec<Value> = (Reason::ALL.into_iter())
        .filter(|reason| !NOT_YET.contains(reason))
        .map(|reason| problem(reason).unwrap())
        .chain([gone])
        .collect();

    for written in problems {
        let read: ProblemRead = serde_json::from_value(written.clone()).unwrap();
        let line = Line::new(
            "kinegraph runs read".to_owned(),
            Said::Refusal(Refused::from(&read)),
            vec![describe()],
        )
        .unwrap();
        assert_eq!(Line::read(&line.text().unwrap()), Ok(line), "{written}");
    }
}

/// A result of `null` is told from none: a result's line whose result is null reads back as it was, and a field `result` written null is a result, which a refusal's line does not hold.
///
/// Scenario: a result's line whose result is null is written and read; it is read again with its `result` left out; then a written refusal's line is read with `result` written null beside its `error`.
///
/// Expected behavior:
/// - the result's line reads back with its result null;
/// - with no `result`, the line is refused as malformed;
/// - the refusal's line with a result of null is refused as malformed.
#[test]
fn a_result_of_null_is_told_from_none() {
    let line = result(Map::new(), Value::Null);
    let written = line.text().unwrap();
    assert!(written.contains(r#""result":null"#), "{written}");
    assert_eq!(Line::read(&written), Ok(line));

    let mut none: Value = serde_json::from_str(&written).unwrap();
    none.as_object_mut().unwrap().remove("result");
    assert_eq!(Line::read(&none.to_string()), Err(NotALine::Malformed));

    let mut refused: Value = serde_json::from_str(&refusal("chek").text().unwrap()).unwrap();
    refused["result"] = Value::Null;
    assert_eq!(Line::read(&refused.to_string()), Err(NotALine::Malformed));
}

/// Another line of the program's writes its texts as the line does: each character that §10 names as its escape, a line feed as `\n`, and no line feed of its own.
///
/// Scenario: a text that holds each character of item 2 of `docs/spec/cli.md` §10, a line feed and the letter `b` is written by the writing that the line shares.
///
/// Expected behavior:
/// - it is the JSON of the text, with each character of §10 written as its escape and never as itself;
/// - it holds no line feed, and reads back as the text.
#[test]
fn another_line_writes_its_texts_as_the_line_does() {
    let characters = named(CLI).unwrap();
    let text: String = characters.iter().chain(['\n', 'b'].iter()).collect();

    let written = written_json(&text).unwrap();

    for character in &characters {
        let escape = format!("\\u{:04x}", u32::from(*character));
        assert!(written.contains(&escape), "{escape}");
        assert!(!written.contains(*character), "{escape}");
    }
    assert!(written.ends_with(r#"\nb""#), "{written}");
    assert!(!written.contains('\n'));
    assert_eq!(serde_json::from_str::<String>(&written).unwrap(), text);
}
