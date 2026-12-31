// SPDX-License-Identifier: Apache-2.0
//! The refusals of the reasons of project §7 and of converting §5, as the walk of every refusal lists them after `write_refused`.

use std::num::NonZeroU32;

use graphs::KindAndVersion;
use kinegraph_output::{
    LockStale, ManifestsNotGiven, NoKind, NotConverted, NotConvertedWhy, NotGivenWhy, PathTaken,
    ProgramRefusal, ProjectRefused,
};
use runs::{Found, Violation};

/// Returns the refusal of a worker's program that gave no manifests, for `why`, having said `said`.
fn not_given(why: NotGivenWhy, said: Option<&str>) -> ProgramRefusal {
    ProgramRefusal::ManifestsNotGiven(Box::new(ManifestsNotGiven {
        command: vec!["./worker".to_owned(), "--manifests".to_owned()],
        why,
        said: said.map(|line| vec![line.to_owned()]),
        said_count: said.map(|_| 1),
    }))
}

/// Returns the refusal of a file that `convert` does not convert, for `why`.
fn not_converted(why: NotConvertedWhy) -> ProgramRefusal {
    ProgramRefusal::NotConverted(NotConverted {
        path: "/srv/refunds/late.json".to_owned(),
        why,
    })
}

/// Returns the refusal that the test lists after `refusal`, from `write_refused` on, as the walk of every refusal does: those of the leaves that work on a project (project §7), `manifests_not_given` twice, since its `status` and its `kind` are of two cases of its `why`, and that of `convert` (converting §5) twice, since its `line` and its `trigger` are of two.
pub(crate) fn after_a_write(refusal: &ProgramRefusal) -> Option<ProgramRefusal> {
    let path = "/srv/refunds/kinegraph.toml".to_owned();
    let next = match refusal {
        ProgramRefusal::WriteRefused(_) => ProgramRefusal::PathTaken(PathTaken { path }),
        ProgramRefusal::PathTaken(_) => ProgramRefusal::ProjectRefused(Box::new(ProjectRefused {
            path,
            violation: Violation {
                at: "/workers/0/cmd".parse().unwrap(),
                expected: "no key of this name".to_owned(),
                found: Found::Array,
            },
        })),
        ProgramRefusal::ProjectRefused(_) => {
            not_given(NotGivenWhy::Ended { status: Some(2) }, Some("no such kind"))
        }
        ProgramRefusal::ManifestsNotGiven(given)
            if matches!(given.why, NotGivenWhy::Ended { status: _ }) =>
        {
            let kind = KindAndVersion::written("shop.refund@1").unwrap();
            not_given(NotGivenWhy::Differs { kind }, None)
        }
        ProgramRefusal::ManifestsNotGiven(_) => ProgramRefusal::LockStale(Box::new(LockStale {
            path: "/srv/refunds/kinds.lock.json".to_owned(),
            added: vec!["shop.refund@2".to_owned()],
            changed: Vec::new(),
            removed: vec!["shop.refund@1".to_owned()],
            added_count: 1,
            changed_count: 0,
            removed_count: 1,
        })),
        ProgramRefusal::LockStale(_) => ProgramRefusal::NoKind(NoKind {
            kind: "shop.refnud@1".to_owned(),
        }),
        ProgramRefusal::NoKind(_) => not_converted(NotConvertedWhy::NotJson {
            line: NonZeroU32::MIN,
            column: NonZeroU32::MIN,
        }),
        ProgramRefusal::NotConverted(refused)
            if matches!(refused.why, NotConvertedWhy::NotJson { line: _, column: _ }) =>
        {
            not_converted(NotConvertedWhy::InputByMapping {
                trigger: "at_the_door".to_owned(),
            })
        }
        ProgramRefusal::NotConverted(_)
        | ProgramRefusal::InvalidWord(_)
        | ProgramRefusal::UnknownLeaf(_)
        | ProgramRefusal::UnknownOption(_)
        | ProgramRefusal::InvalidVariable(_)
        | ProgramRefusal::InvalidArgument(_)
        | ProgramRefusal::Unconfirmed(_)
        | ProgramRefusal::NoSpace
        | ProgramRefusal::CredentialUnusable(_)
        | ProgramRefusal::NoFile(_)
        | ProgramRefusal::ReadRefused(_)
        | ProgramRefusal::FileUnreadable(_)
        | ProgramRefusal::SettingsRefused(_)
        | ProgramRefusal::StoreRefused(_)
        | ProgramRefusal::StoreUnreachable(_)
        | ProgramRefusal::ListenRefused(_)
        | ProgramRefusal::RunnerRefused(_)
        | ProgramRefusal::ServerUnreachable(_)
        | ProgramRefusal::ServerUnverified(_)
        | ProgramRefusal::LeafTimedOut(_)
        | ProgramRefusal::NotReady(_)
        | ProgramRefusal::UnchangedRetry(_)
        | ProgramRefusal::ReplyUnread(_)
        | ProgramRefusal::DocumentRefused(_)
        | ProgramRefusal::ScenarioRefused(_)
        | ProgramRefusal::NotPassed(_) => return None,
    };
    Some(next)
}
