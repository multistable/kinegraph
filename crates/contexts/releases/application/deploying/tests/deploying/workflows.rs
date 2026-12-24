// SPDX-License-Identifier: Apache-2.0
//! `workflows` lists a space's workflows in pages, each with `next` where more remain, and reads `after` back as a workflow's name (API §5, §7.2).

use at_once::at_once;
use graphs::WorkflowName;
use kinegraph_deploying::{NotListed, workflows};
use releases::{Workflow, WorkflowsBody, WorkflowsReply};

use crate::keeping::{Fault, Keeping};
use crate::{deploy, document, kept, shop};

/// Returns the body of `workflows` with `limit` and `after`.
fn body(limit: Option<u8>, after: Option<&str>) -> WorkflowsBody {
    WorkflowsBody {
        limit,
        after: after.map(str::to_owned),
    }
}

/// Returns the names of the workflows that `reply` lists, and its `next`.
fn names(reply: WorkflowsReply) -> (Vec<String>, Option<String>) {
    (
        (reply.items.iter())
            .map(|item| item.name.as_str().to_owned())
            .collect(),
        reply.next,
    )
}

/// Returns an adapter in which `names` were deployed in `shop`, one revision each.
fn deployed(names: &[&str]) -> Keeping {
    let adapter = Keeping::default();
    let revisions: Vec<_> = (names.iter())
        .map(|name| kept(name, &document(name, &1.into()).to_string(), &[]))
        .collect();
    deploy(&adapter, &shop(), &revisions);
    adapter
}

/// A space's workflows are listed in pages in the order of their names, compared byte by byte, and a page after which more remain says `next`, the name of its last, from which the next page reads on.
///
/// Scenario: `orders`, `re-run` and `refunds` were deployed in `shop`; `workflows` is asked for two, then for two past the first page's `next`, then for three, then with no member.
///
/// Expected behavior:
/// - the first page is `orders` and `re-run`, with `next` `re-run`;
/// - the second is `refunds`, with no `next`;
/// - three are the three, with no `next`, since none remain;
/// - with no member, the three, with no `next`;
/// - each workflow is listed with the digest of its live revision.
#[test]
fn a_space_s_workflows_are_listed_in_pages_that_say_next_where_more_remain() {
    let adapter = deployed(&["refunds", "orders", "re-run"]);
    let ask = |body: &WorkflowsBody| at_once(workflows(&adapter, &shop(), body)).unwrap();

    let first = ask(&body(Some(2), None)).unwrap();
    let second = ask(&body(Some(2), first.next.as_deref())).unwrap();
    let three = ask(&body(Some(3), None)).unwrap();
    let all = ask(&body(None, None)).unwrap();

    let all_names = vec![
        "orders".to_owned(),
        "re-run".to_owned(),
        "refunds".to_owned(),
    ];
    assert_eq!(
        names(first),
        (
            vec!["orders".to_owned(), "re-run".to_owned()],
            Some("re-run".to_owned())
        )
    );
    assert_eq!(names(second), (vec!["refunds".to_owned()], None));
    assert_eq!(names(three), (all_names.clone(), None));
    assert_eq!(
        all.items,
        (all_names.iter())
            .map(|name| Workflow {
                name: WorkflowName::written(name).unwrap(),
                revision: Some(kept(name, &document(name, &1.into()).to_string(), &[]).digest),
            })
            .collect::<Vec<_>>()
    );
    assert_eq!(all.next, None);
}

/// A page whose `limit` is left out holds 50, and one whose `limit` is outside 1 to 100 is read as the nearer bound.
///
/// Scenario: 101 workflows, `w000` to `w100`, were deployed in `shop`; `workflows` is asked with no `limit`, with `limit` 0, and with `limit` 101.
///
/// Expected behavior:
/// - with no `limit`, `w000` to `w049`, with `next` `w049`;
/// - with 0, `w000` alone, with `next` `w000`;
/// - with 101, `w000` to `w099`, with `next` `w099`.
#[test]
fn a_page_holds_50_where_limit_is_left_out_and_its_bound_where_it_is_past_it() {
    let names_given: Vec<String> = (0..=100).map(|index| format!("w{index:03}")).collect();
    let adapter = deployed(&names_given.iter().map(String::as_str).collect::<Vec<_>>());
    let ask = |limit: Option<u8>| {
        names(
            at_once(workflows(&adapter, &shop(), &body(limit, None)))
                .unwrap()
                .unwrap(),
        )
    };
    let first = |count: usize| {
        (
            names_given[..count].to_vec(),
            Some(names_given[count - 1].clone()),
        )
    };

    assert_eq!(ask(None), first(50));
    assert_eq!(ask(Some(0)), first(1));
    assert_eq!(ask(Some(101)), first(100));
}

/// An `after` not written as a workflow's name is no `next` that the server made.
///
/// Scenario: `orders` was deployed in `shop`; `workflows` is asked past `Orders`, past an empty text, and past `orders--two`; then past `Orders` of an adapter that answers that it is unavailable, and of one that answers that what it keeps cannot be read.
///
/// Expected behavior:
/// - each is `AfterNotMade`, of the faulting adapters too, since `after` is read before what keeps the deployments is asked.
#[test]
fn an_after_not_written_as_a_workflow_s_name_was_not_made_by_the_server() {
    let adapter = deployed(&["orders"]);

    for after in ["Orders", "", "orders--two"] {
        assert_eq!(
            at_once(workflows(&adapter, &shop(), &body(None, Some(after)))).unwrap(),
            Err(NotListed::AfterNotMade),
            "{after:?}"
        );
    }
    for fault in [Fault::Unavailable, Fault::Unreadable] {
        let faulting = Keeping::with(fault);
        assert_eq!(
            at_once(workflows(&faulting, &shop(), &body(None, Some("Orders")))).unwrap(),
            Err(NotListed::AfterNotMade)
        );
    }
}

/// An `after` written as a workflow's name that no workflow of the space has is read past, as the port reads it: the list goes on from the first name past it.
///
/// Scenario: `orders` and `refunds` were deployed in `shop`; `workflows` is asked past `orders-x`, which falls between the two, past `zzz`, which falls past the last, and past `a`, which falls before the first.
///
/// Expected behavior:
/// - past `orders-x`, it lists `refunds`, with no `next`;
/// - past `zzz`, it lists none, with no `next`;
/// - past `a`, it lists both, with no `next`.
#[test]
fn an_after_written_as_a_name_that_no_workflow_has_is_read_past() {
    let adapter = deployed(&["orders", "refunds"]);
    let ask = |after| at_once(workflows(&adapter, &shop(), &body(None, Some(after)))).unwrap();

    assert_eq!(
        ask("orders-x").map(names),
        Ok((vec!["refunds".to_owned()], None))
    );
    assert_eq!(ask("zzz").map(names), Ok((Vec::new(), None)));
    assert_eq!(
        ask("a").map(names),
        Ok((vec!["orders".to_owned(), "refunds".to_owned()], None))
    );
}

/// What keeps the deployments that does not serve the call, or cannot read what it holds, is said so.
///
/// Scenario: `workflows` is asked of an adapter that answers that it is unavailable, and of one that answers that what it keeps cannot be read.
///
/// Expected behavior:
/// - the first is `Unavailable`, the second `Unreadable`.
#[test]
fn a_store_that_does_not_serve_the_call_or_cannot_read_is_said_so() {
    let ask = |fault: Fault| {
        at_once(workflows(&Keeping::with(fault), &shop(), &body(None, None))).unwrap()
    };

    assert_eq!(ask(Fault::Unavailable), Err(NotListed::Unavailable));
    assert_eq!(ask(Fault::Unreadable), Err(NotListed::Unreadable));
}
