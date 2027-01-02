// SPDX-License-Identifier: Apache-2.0
//! The two sentences of each of the program's own reasons: its message, which says what happened, and its fix, which says what to do next, as an instruction.
//!
//! Both are the same each time that a reason is given (command line §2), so a reader never reads them to learn what happened: what differs is in the details. A fix never repeats its message. The fixes of project §7's reasons and of converting §5's, and the three longest of the command line's, stand apart, as constants, which keeps the match of every fix within a function's length.

use crate::ProgramReason;

/// The fix of `credential_unusable` (command line §5).
const CREDENTIAL_UNUSABLE: &str = "Mend what `source` names as `why` says: the variable `KINEGRAPH_CREDENTIAL`, or the file that `KINEGRAPH_CREDENTIAL_FILE` names, holds the credential alone, readable, with no white space inside and no control character, in at most 8 KiB.";

/// The fix of `store_refused` (command line §5).
const STORE_REFUSED: &str = "Mend what `why` names: for `version`, run `kinegraph migrate` on a store that is older or missing, or start a build that serves the store's version; for `not_moved`, mend in the store what `said` or `table` names, then run `kinegraph migrate` again; for `memory`, run no `migrate`, since a store in memory is made anew at each start; for `in_use`, stop what holds the store; for `other_runner`, set `runner.kind` to the runner that has served the store, or give `store.data` another file, or `store.schema` another name; for `not_verified`, let the database at `host` offer encryption, with a certificate for that host, and give `store.ca` the file of certificates that vouch for it where the system's own do not; for `not_a_store`, where `path` is given, restore the file from a copy, or give `store.data` another file, knowing that a development server, or `migrate`, makes a new and empty store there, and where `schema` is given, give `store.schema` another name, knowing that a development server, or `migrate`, makes a new and empty store there; for `not_admitted` and `not_made`, where `path` is given, let the server make and write the file that `store.data` names, and where `setting` is given, keep that file where the system keeps that setting, as a disk of the machine's own does, and where `sqlstate` is given, make the database that `store.url` names where it is not there, or give `store.url` another database where that one takes no connections, and let the user that it names into it, by the password that `store.password_file` holds, and where `sqlstate` or `schema` is given, let that user make and use the schema that `store.schema` names, or give `store.schema` another name where the database keeps that one for itself.";

/// The fix of `path_taken` (project §7).
const PATH_TAKEN: &str =
    "Give a name or a folder at which nothing stands, or move what stands at `path` away.";

/// The fix of `project_refused` (project §7).
const PROJECT_REFUSED: &str = "Mend the project file at `path` where `violation` points, to what `violation` says was expected there.";

/// The fix of `manifests_not_given` (project §7).
const MANIFESTS_NOT_GIVEN: &str = "Make the program that `command` names write its lock file on one line, and end with status 0, when it is started with `--manifests`: `why` says what it did, and `said` holds the last lines that it wrote on standard error.";

/// The fix of `lock_stale` (project §7).
const LOCK_STALE: &str = "Write the lock file by giving the same invocation without `--check`: `added`, `changed` and `removed` say how it differs, and, where the three are empty, the folder holds no lock file that can be read as one.";

/// The fix of `not_passed` (command line §5).
const NOT_PASSED: &str = "Read each scenario's differences, and mend the document or the scenario that is wrong; where what differs is the output of an effect or a process given no stand-in, give it one in the scenario, or, for a kind of the project's own, change the first example in the kind's code and write the lock file again with `kinds lock`.";

/// The fix of `no_kind` (project §7).
const NO_KIND: &str = "Ask for a kind and version that `kinds list` of the folder names, or give its program's manifest to the lock file with `kinds lock`.";

/// The fix of `not_converted` (converting §5).
const NOT_CONVERTED: &str = "Do what `why` asks: for `not_json`, mend the file where `line` and `column` point; for `not_old`, name a document of the old format, or, since a scenario is converted with `--document`, an old scenario beside the converted document that it rehearses; for `input_by_mapping`, write the scenario's `event` by hand, the one from which the mapping of the trigger that `trigger` names makes the run's input.";

impl ProgramReason {
    /// Returns the reason's message: one sentence that says what happened.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidWord => "A word of the invocation is not text: its bytes are not UTF-8.",
            Self::UnknownLeaf => "The invocation names no leaf of the tree.",
            Self::UnknownOption => {
                "A word that opens with `--` is no option that the invocation takes where it stands."
            }
            Self::InvalidVariable => {
                "A variable that the program reads holds a value that the program does not understand."
            }
            Self::InvalidArgument => {
                "An argument or an option's value is not of the form that the leaf takes, or one that the leaf needs is missing."
            }
            Self::Unconfirmed => "The leaf is destructive, and was not given `--yes`.",
            Self::NoSpace => "The leaf asks a server about a space, and was given none.",
            Self::CredentialUnusable => {
                "What is to hold the credential holds none that can be sent."
            }
            Self::NoFile => "A file that the invocation names is not there.",
            Self::ReadRefused => "The system refuses to read a file that the invocation names.",
            Self::FileUnreadable => {
                "A file that the invocation names is not text, or not of the form that is read there."
            }
            Self::SettingsRefused => "The settings that the leaf reads do not pass.",
            Self::StoreRefused => {
                "The store that the settings name is refused, for the reason that `why` names."
            }
            Self::StoreUnreachable => "The store that the settings name does not answer.",
            Self::ListenRefused => "The server cannot listen where its `listen` setting says.",
            Self::RunnerRefused => {
                "The server ended, since its runner can carry out no command of its runs any longer."
            }
            Self::ServerUnreachable => "The server did not answer the leaf.",
            Self::ServerUnverified => "The server's certificate is not verified.",
            Self::LeafTimedOut => {
                "The leaf did not finish within the time that its description states."
            }
            Self::NotReady => "A check of `doctor` failed.",
            Self::UnchangedRetry => {
                "The session gave the same invocation, refused the same way, twice before."
            }
            Self::ReplyUnread => {
                "The server's reply is neither what the call answers nor a problem."
            }
            Self::DocumentRefused => "The check refuses the document.",
            Self::ScenarioRefused => "A scenario does not fit its document, so none is rehearsed.",
            Self::NotPassed => "A scenario that was rehearsed does not pass.",
            Self::WriteRefused => "The system refuses a write that the leaf was asked to make.",
            Self::PathTaken => {
                "Something stands where the leaf would make a new folder or write a new file."
            }
            Self::ProjectRefused => {
                "The project file is TOML, and is not what the project page states of it."
            }
            Self::ManifestsNotGiven => {
                "A worker's program, asked for its manifests, did not give a lock file."
            }
            Self::LockStale => "The lock file is not what the workers' programs give.",
            Self::NoKind => {
                "Neither the build nor the folder's lock file holds a manifest of the kind."
            }
            Self::NotConverted => {
                "The file is text, and cannot be converted, for the reason that `why` names."
            }
        }
    }

    /// Returns the reason's fix: what to do next, as an instruction.
    #[must_use]
    pub const fn fix(self) -> &'static str {
        match self {
            Self::InvalidWord => {
                "Give each word as UTF-8 text: `index` counts the word that is not, from 1 after the program's name."
            }
            Self::UnknownLeaf => {
                "Name a leaf of the tree, or give describe a name that a line can hold: the next actions name the nearest and list every leaf."
            }
            Self::UnknownOption => {
                "Give only the options that the leaf's description lists, after its path: `closest` names those nearest to what was given."
            }
            Self::InvalidVariable => {
                "Set the variable that `variable` names to a value of the form that `expected` says, or unset it."
            }
            Self::InvalidArgument => {
                "Give the argument that `argument` names in the form that `expected` says, and one of `valid` where it lists them: the next actions open with the leaf's first example."
            }
            Self::Unconfirmed => {
                "Read what `would` says that the leaf would do, and give the same invocation with `--yes` to confirm it."
            }
            Self::NoSpace => {
                "Name the space with `--space`, or with the variable `KINEGRAPH_SPACE`."
            }
            Self::CredentialUnusable => CREDENTIAL_UNUSABLE,
            Self::NoFile => {
                "Name a file that is there: `path` is where the system looked, or, where the folder that the program was started in cannot be read, the path that was given; then start the program in a folder that is there, or give an absolute path."
            }
            Self::ReadRefused => {
                "Let the program read the file at `path`, or name another: `why` is what the system said."
            }
            Self::FileUnreadable => {
                "Name a file of UTF-8 text, and for `--config` or a project file one of TOML, mending it where `line` and `column` point."
            }
            Self::SettingsRefused => {
                "Make each change that `settings` lists, in the layer that it names, and give the same invocation again."
            }
            Self::StoreRefused => STORE_REFUSED,
            Self::StoreUnreachable => {
                "Give the same invocation again once the store that the settings name answers."
            }
            Self::ListenRefused => {
                "Stop what listens there, or give `listen` an address that this machine has and the system permits, as `why` says."
            }
            Self::RunnerRefused => {
                "Mend what `said` names, in the runner's settings or in what the runner reaches, then start the server again."
            }
            Self::ServerUnreachable => {
                "Give the same invocation again once the server that `server` names answers, or name another server."
            }
            Self::ServerUnverified => {
                "Have whoever runs the server that `server` names give it a certificate for its name that the system's own certificates verify."
            }
            Self::LeafTimedOut => {
                "Give the same invocation again later, or ask the leaf for less where its description states an option that bounds its work."
            }
            Self::NotReady => {
                "Mend each check that failed as its own fix says, and run `kinegraph doctor` again."
            }
            Self::UnchangedRetry => {
                "Change the invocation as the repeated refusal's `fix` says before giving it again."
            }
            Self::ReplyUnread => {
                "Have whoever runs the server check that it is a kinegraph server whose replies this build reads: `status`, where it is given, is the reply's."
            }
            Self::DocumentRefused => {
                "Mend each finding where its `at` points, as the fix of its rule says, and check the document again."
            }
            Self::ScenarioRefused => {
                "Mend each scenario that `scenarios` lists where its pointers say, and test again."
            }
            Self::NotPassed => NOT_PASSED,
            Self::WriteRefused => {
                "Let the program write at `path`, or name another path: `why` is what the system said, or, where the folder that the program was started in cannot be read, that and what to do."
            }
            Self::PathTaken => PATH_TAKEN,
            Self::ProjectRefused => PROJECT_REFUSED,
            Self::ManifestsNotGiven => MANIFESTS_NOT_GIVEN,
            Self::LockStale => LOCK_STALE,
            Self::NoKind => NO_KIND,
            Self::NotConverted => NOT_CONVERTED,
        }
    }
}
