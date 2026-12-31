// SPDX-License-Identifier: Apache-2.0
//! A template (document §4), judged where it stands and given as it was judged: a text at a
//! position that takes one, in which every `{{` opens a slot that the first `}}` after it closes,
//! and each slot holds a path, parsed within the bounds of an expression (bounds §2). What the
//! path reads is judged in `reads.rs`, as every read is.

use graphs::Rule;
use jsonata::{Path, Refusal};
use pointer::Pointer;
use serde_json::Value;
use template::{Part, Unclosed};

use super::{bounds, refused};
use crate::findings::{Findings, Refused};
use crate::graph::Template;

/// Returns the template that `text`, at `at`, writes; none where it has no slot, and so is a
/// literal; and refused, with a finding at each slot that holds no path, or with one where a slot
/// is never closed.
pub(super) fn template(
    findings: &mut Findings,
    at: &Pointer,
    text: &str,
) -> Result<Option<Template>, Refused> {
    let parts = match template::parts(text) {
        Ok(None) => return Ok(None),
        Ok(Some(parts)) => parts,
        Err(Unclosed { at: before }) => {
            let message = format!(
                "A slot opens with \"{{{{\" and closes with the first \"}}}}\" after it, and the \
                 one that opens at this text's character {} is never closed.",
                before + 1
            );
            return Err(findings.add(at.clone(), Rule::WrongForm, message));
        }
    };
    let parts: Vec<_> = (parts.into_iter())
        .map(|part| match part {
            Part::Text(text) => Ok(Part::Text(text)),
            Part::Slot(slot) => path(findings, at, slot).map(Part::Slot),
        })
        .collect();
    Ok(Some(Template {
        text: text.to_owned(),
        parts: parts.into_iter().collect::<Result<_, _>>()?,
    }))
}

/// Returns the path that `slot`, the text of a slot of the template at `at`, holds; refused, with
/// a finding that names the slot by its text, where it is no path within the bounds of an
/// expression, by the rule that refuses a predicate's subject (document §7, 10).
fn path(findings: &mut Findings, at: &Pointer, slot: &str) -> Result<Path, Refused> {
    Path::parse(slot, bounds()).map_err(|refusal| {
        let (rule, why) = refused(&refusal, slot);
        let why = match refusal {
            Refusal::NoPath => "it is an expression that is more than keys and indexes.".to_owned(),
            Refusal::Long { characters: _ }
            | Refusal::Deep
            | Refusal::Unread(_)
            | Refusal::WritesFunction
            | Refusal::AppliesInPart
            | Refusal::NamesFunction { name: _ }
            | Refusal::WritesOperator { operator: _ } => why,
        };
        let quoted = Value::from(slot);
        let message = format!("A slot holds a path, and the slot {quoted} holds none: {why}");
        findings.add(at.clone(), rule, message)
    })
}
