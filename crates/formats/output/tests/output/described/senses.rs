// SPDX-License-Identifier: Apache-2.0
//! A name's senses, as `describe` gives them, against the tables of command line §7 and the schema that the crate writes for what `describe` gives.

use graphs::Rule;
use kinegraph_output::{
    Described, EventName, EventSense, LeafDescription, Program, ProgramReason, ProgramReasonItem,
    Reason, ReasonItem, ReasonSense, RuleItem, Sense, Senses, SettingSense, WordSense,
};
use serde_json::{Value, json};

use super::leaves::serve;
use crate::schemas::{complaints_of_at, schema_at, with};

/// Where the crate writes the schema of what `describe` gives.
const SCHEMA: &str = "contracts/schemas/leaf.v1.json";

/// Returns a sense of each kind, in the order of command line §7: a reason of the API's and one of the program's own, a rule, an event, a setting, a word of a page, and a word of contexts §3, which holds its part.
fn every_kind() -> Vec<Sense> {
    vec![
        Sense::Reason(ReasonSense::Server(ReasonItem::from(Reason::NotFound))),
        Sense::Reason(ReasonSense::Program(ProgramReasonItem::from(
            ProgramReason::UnknownLeaf,
        ))),
        Sense::Rule(RuleItem::from(Rule::NotJson)),
        Sense::Event(EventSense::from(EventName::End)),
        Sense::Setting(SettingSense::new("mode", "How the server runs.")),
        Sense::Word(WordSense::new(
            "**check**, of `doctor`",
            "cli.md",
            None,
            "one thing that it looks at, by its `id` (§8)",
        )),
        Sense::Word(WordSense::new(
            "answer",
            "contexts.md",
            Some("runs"),
            "what a person gives an approval or a held firing",
        )),
    ]
}

/// Returns the complaints of `Described` about `value`.
fn complaints(value: &Value) -> Result<Vec<String>, String> {
    complaints_of_at(SCHEMA, "Described", value)
}

/// What `describe` gives of a name that is no leaf's path is its senses alone, each an object of one member named for its kind; and each passes the schema, alone and beside a leaf.
///
/// Scenario: the senses of each kind are made into the answer of a name that is no leaf's path, written, and validated against `Described`; then the same senses beside a leaf's description; then a sense of a kind that a later build adds.
///
/// Expected behavior:
/// - the answer is `senses` alone, each sense one member named `reason`, `reason`, `rule`, `event`, `setting`, `word` and `word`, in that order;
/// - the word of contexts §3 holds its `part`, and the word of a page holds none;
/// - each answer passes, and so does the sense of a later kind.
#[test]
fn a_name_s_senses_are_each_one_member_named_for_its_kind() {
    let senses = Senses::new(every_kind()).unwrap();
    let alone = Described::Senses {
        senses: senses.clone(),
    };

    let written = serde_json::to_value(&alone).unwrap();

    let kinds: Vec<Vec<&str>> = (written["senses"].as_array().unwrap().iter())
        .map(|sense| {
            sense
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect()
        })
        .collect();
    let names = [
        "reason", "reason", "rule", "event", "setting", "word", "word",
    ];
    assert_eq!(kinds, names.map(|name| vec![name]));
    assert_eq!(written["senses"][6]["word"]["part"], "runs");
    assert_eq!(written["senses"][5]["word"].get("part"), None);
    let leaf = serde_json::to_value(LeafDescription::new(serve()).unwrap()).unwrap();
    let beside = json!({"leaf": leaf, "senses": written["senses"]});
    let later = json!({"senses": [{"workflow": {"name": "refund"}}]});
    for answer in [&written, &beside, &later] {
        assert_eq!(complaints(answer), Ok(Vec::new()), "{answer}");
    }
}

/// The schema refuses an answer of senses that is not of their form: none, a sense of two members, of two kinds, of a known kind with a member beside it, or of a later kind with one beside it, a sense of a kind of this build that is not of its kind's form, and `senses` beside `program`.
///
/// Scenario: the answer of the senses of each kind is given an empty list of senses; a sense that holds both `word` and `rule`; a word's sense with `note` beside `word`; a sense of the later kind `workflow` with `rank` beside it; a word's sense without its `meaning`; a reason's sense that is a text; and the program beside its senses.
///
/// Expected behavior:
/// - each is refused: a sense is one member alone, of a known kind or of a later one.
#[test]
fn an_answer_of_senses_out_of_form_is_refused() {
    let written = serde_json::to_value(Described::Senses {
        senses: Senses::new(every_kind()).unwrap(),
    })
    .unwrap();
    let word = written["senses"][5]["word"].clone();
    let rule = written["senses"][2]["rule"].clone();
    let without_meaning = with(&word, "", "meaning", None);

    for planted in [
        json!({"senses": []}),
        json!({"senses": [{"word": word, "rule": rule}]}),
        json!({"senses": [{"word": word, "note": 1}]}),
        json!({"senses": [{"workflow": {}, "rank": 1}]}),
        json!({"senses": [{"word": without_meaning}]}),
        json!({"senses": [{"reason": "not_found"}]}),
        with(&written, "", "program", Some(json!({"name": "kinegraph"}))),
    ] {
        assert_ne!(complaints(&planted), Ok(Vec::new()), "{planted}");
    }
}

/// A leaf's answer holds `senses` only where its words have some, and passes the schema either way.
///
/// Scenario: `serve`'s description is written as `describe` gives it, with no senses beside it, and then with a word's sense beside it; each is validated against `Described`.
///
/// Expected behavior:
/// - with no senses, the answer holds `leaf` alone, and no member `senses`;
/// - with a sense, it holds `leaf` and `senses`, that sense alone;
/// - each passes.
#[test]
fn a_leaf_s_answer_holds_senses_only_where_its_words_have_some() {
    let leaf = || Box::new(LeafDescription::new(serve()).unwrap());
    let sense = every_kind().into_iter().nth(5).unwrap();
    let senses = Senses::new(vec![sense.clone()]);

    let none = serde_json::to_value(Described::Leaf {
        leaf: leaf(),
        senses: None,
    })
    .unwrap();
    let some = serde_json::to_value(Described::Leaf {
        leaf: leaf(),
        senses,
    })
    .unwrap();

    let keys = |answer: &Value| {
        answer
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&none), ["leaf"]);
    assert_eq!(keys(&some), ["leaf", "senses"]);
    assert_eq!(
        some["senses"],
        json!([serde_json::to_value(sense).unwrap()])
    );
    for answer in [&none, &some] {
        assert_eq!(complaints(answer), Ok(Vec::new()), "{answer}");
    }
}

/// Each answer of `describe` reads past a member that this build does not know beside the one that names its case, as a reader reads past what a later build adds (versions §2).
///
/// Scenario: the program's answer, a leaf's and a name's senses are each written, and each is given a member `note` beside `program`, `leaf` or `senses`; each is validated against `Described`.
///
/// Expected behavior:
/// - each passes.
#[test]
fn an_answer_reads_past_a_member_that_this_build_does_not_know() {
    let answers = [
        Described::Program {
            program: Program::of("1.2.3", "Apache-2.0"),
        },
        Described::Leaf {
            leaf: Box::new(LeafDescription::new(serve()).unwrap()),
            senses: None,
        },
        Described::Senses {
            senses: Senses::new(every_kind()).unwrap(),
        },
    ];

    for answer in answers {
        let written = serde_json::to_value(answer).unwrap();
        let noted = with(
            &written,
            "",
            "note",
            Some(json!("a member of a later build")),
        );

        assert_eq!(complaints(&noted), Ok(Vec::new()), "{noted}");
    }
}

/// There are no senses where there is none: a name with no sense has no answer of senses.
///
/// Scenario: senses are made of an empty list, and of one sense.
///
/// Expected behavior:
/// - the first is none; the second holds its sense.
#[test]
fn senses_hold_one_at_least() {
    let one = every_kind().into_iter().take(1).collect::<Vec<_>>();

    assert_eq!(Senses::new(Vec::new()), None);
    assert_eq!(
        Senses::new(one.clone()).map(|senses| senses.senses().to_vec()),
        Some(one)
    );
}

/// A reason of the program's own has the members of the API's reason item but `status`, and its `title` is its message (command line §2, §7).
///
/// Scenario: each of the program's own reasons is written as its sense, beside the API's `not_found`.
///
/// Expected behavior:
/// - each holds the keys of the API's item, in their order, but `status`;
/// - each one's `reason`, `code`, `title`, `details`, `answers` and `fix` are its name, its code, its message, its details' keys, who answers it and its fix.
#[test]
fn a_program_reason_s_sense_holds_the_api_s_members_but_status() {
    let api = serde_json::to_value(ReasonItem::from(Reason::NotFound)).unwrap();
    let keys: Vec<&String> = (api.as_object().unwrap().keys())
        .filter(|key| *key != "status")
        .collect();

    for reason in ProgramReason::ALL {
        let sense = serde_json::to_value(ProgramReasonItem::from(reason)).unwrap();

        assert_eq!(
            sense.as_object().unwrap().keys().collect::<Vec<_>>(),
            keys,
            "{}",
            reason.name()
        );
        assert_eq!(
            sense,
            json!({
                "reason": reason.name(),
                "code": reason.code(),
                "title": reason.message(),
                "details": reason.details(),
                "answers": reason.answers(),
                "fix": reason.fix(),
            })
        );
    }
}

/// A rule's sense is the rule as `contracts/rules.json` holds it.
///
/// Scenario: each rule is written as its sense, and set beside the item of the same place in the committed `contracts/rules.json`.
///
/// Expected behavior:
/// - each is that item, member for member.
#[test]
fn a_rule_s_sense_is_its_item_of_the_rules_file() {
    let rules: Value =
        serde_json::from_str(include_str!("../../../../../../contracts/rules.json")).unwrap();
    let items = rules["items"].as_array().unwrap();

    assert_eq!(items.len(), Rule::ALL.len());
    for (rule, item) in Rule::ALL.iter().zip(items) {
        assert_eq!(
            &serde_json::to_value(RuleItem::from(*rule)).unwrap(),
            item,
            "{}",
            rule.name()
        );
    }
}

/// An event's sense holds the sentence that the line's schema gives the event.
///
/// Scenario: each event's name is written as its sense, and its `description` is set beside that of the case of `Event` in the line's schema whose `event` is that name.
///
/// Expected behavior:
/// - each is the same sentence.
#[test]
fn an_event_s_sense_holds_the_line_s_sentence_of_it() {
    let line = schema_at("contracts/schemas/line.v1.json").unwrap();
    let cases = line["$defs"]["Event"]["anyOf"].as_array().unwrap();

    for event in EventName::ALL {
        let sense = serde_json::to_value(EventSense::from(event)).unwrap();
        let case = (cases.iter())
            .find(|case| case["properties"]["event"]["const"] == event.name())
            .unwrap();

        assert_eq!(sense["event"], event.name());
        assert_eq!(
            sense["description"],
            case["description"],
            "{}",
            event.name()
        );
    }
}
