// SPDX-License-Identifier: Apache-2.0
//! The names by which a project's files are known in its folder, the five of project §1's table, each stated once for every leaf that works on a project.

/// The name of the project file in the project's folder (project §1, §2).
pub const PROJECT_FILE: &str = "kinegraph.toml";

/// How a document's name ends, by which a leaf takes it from a folder (project §1, command line §8).
pub const DOCUMENT_ENDING: &str = ".workflow.json";

/// How a scenario's name ends, by which a leaf takes it from a folder (project §1, command line §8).
pub const SCENARIO_ENDING: &str = ".scenario.json";

/// The name of the lock file in a folder (project §1, manifest §5).
pub const LOCK_FILE: &str = "kinds.lock.json";

/// The name of the event file in the project's folder: one event that a run of the project's workflow is started with (project §1).
pub const EVENT_FILE: &str = "event.json";
