// SPDX-License-Identifier: Apache-2.0
//! What `doctor` says, check by check: its result, and the details of `not_ready` (command line §8).
//!
//! A [`Check`] holds its `id` and its `outcome`, and what the outcome holds beside it: `found`, `fix`, `reason` and `next` of one that was run, `why` of one that was not. What a check found has keys of its own for each check that its row gives some to, so [`Check::new`] refuses a check that holds what another check finds. [`Checks`] holds every check of the table, in its order, so [`Checks::new`] refuses a list that is not the table's, and one in which a check was run, or not run, otherwise than its row's "Run where" says. [`Checks::split`] says which the checks are: [`NoneFailed`], `doctor`'s result, where none failed, and [`NotReady`], the details of `not_ready`, where one did; each is made by it alone, so a result holds no failed check and a refusal holds one. The schema of the result says so too: no check's `outcome` is `failed`. That the ids, their order and the keys of `found` are §8's table is held by `the_checks_are_section_8s_table`.

use std::borrow::Cow;

use access::RoleOrDev;
use own_members::own_members_only;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serialize;
use serde_json::{Value, json};

use crate::LineReason;
use crate::line::NextAction;

/// Which check, by its `id` in §8's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckId {
    /// The settings that `--config` names.
    Settings,
    /// The server, which answers `GET /v1/describe`.
    Server,
    /// The server's store, by `GET /readyz`.
    Store,
    /// The program's version beside the server's.
    Build,
    /// The credential that the program presents.
    Credential,
    /// The principal's role in the space that is named.
    Space,
}

impl CheckId {
    /// Every check, in the order in which `doctor` runs them.
    pub const ALL: [Self; 6] = [
        Self::Settings,
        Self::Server,
        Self::Store,
        Self::Build,
        Self::Credential,
        Self::Space,
    ];

    /// Returns the check's `id`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Server => "server",
            Self::Store => "store",
            Self::Build => "build",
            Self::Credential => "credential",
            Self::Space => "space",
        }
    }

    /// Returns the check that this one rests on, which it is run only after: `server` for `store`, `build` and `credential`; `credential` for `space`; none for `settings` and `server` (command line §8).
    const fn rests_on(self) -> Option<Self> {
        match self {
            Self::Store | Self::Build | Self::Credential => Some(Self::Server),
            Self::Space => Some(Self::Credential),
            Self::Settings | Self::Server => None,
        }
    }

    /// Returns whether the check may be not run as `not_given`: it runs on what an invocation may not give, as `settings` and `space` do.
    const fn may_be_not_given(self) -> bool {
        match self {
            Self::Settings | Self::Space => true,
            Self::Server | Self::Store | Self::Build | Self::Credential => false,
        }
    }

    /// Returns the index of the case of [`Found`] that the check's row names keys for, in the order in which `Found` states its cases; none for a check whose row names no keys.
    const fn found_case(self) -> Option<usize> {
        match self {
            Self::Build => Some(0),
            Self::Credential => Some(1),
            Self::Space => Some(2),
            Self::Settings | Self::Server | Self::Store => None,
        }
    }

    /// Returns whether what the check finds is of the kind that `found` is: none of them for a check whose row gives no keys.
    const fn finds(self, found: &Found) -> bool {
        match (self, found) {
            (
                Self::Build,
                Found::Build {
                    program: _,
                    server: _,
                },
            )
            | (Self::Credential, Found::Credential { principal: _ })
            | (Self::Space, Found::Space { role: _ }) => true,
            (
                Self::Settings | Self::Server | Self::Store | Self::Credential | Self::Space,
                Found::Build {
                    program: _,
                    server: _,
                },
            )
            | (
                Self::Settings | Self::Server | Self::Store | Self::Build | Self::Space,
                Found::Credential { principal: _ },
            )
            | (
                Self::Settings | Self::Server | Self::Store | Self::Build | Self::Credential,
                Found::Space { role: _ },
            ) => false,
        }
    }
}

/// What a check that was run read, under the keys that its row gives. It is published as `DoctorFound`, since the line's schema publishes another `Found`, what `malformed` finds. Its cases are told apart by the check's `id` beside it: each check of a row that names keys holds that row's case, this build gives no `found` to one of a row that names none, and one whose `id` no row of this build names holds any object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "DoctorFound", transform = found_later)]
pub enum Found {
    /// Of `build`: the two versions.
    Build {
        /// The program's version.
        program: String,
        /// The server's version.
        server: String,
    },
    /// Of `credential`: the principal, as `whoami` names it.
    Credential {
        /// The principal's name.
        principal: String,
    },
    /// Of `space`: the principal's role in the space.
    Space {
        /// The role, as `whoami` writes it, which is `dev` of the development identity.
        role: RoleOrDev,
    },
}

/// How a check came out, with what that outcome holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum CheckOutcome {
    /// It passed.
    Passed {
        /// What it read, where its row names keys for it and it read them.
        #[serde(skip_serializing_if = "Option::is_none")]
        found: Option<Found>,
    },
    /// It failed.
    Failed {
        /// What it read, where its row names keys for it and it read them.
        #[serde(skip_serializing_if = "Option::is_none")]
        found: Option<Found>,
        /// What to do.
        fix: String,
        /// Where a leaf or a call that it asked refused: that refusal's reason, whose fix is then the check's.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<String>")]
        reason: Option<LineReason>,
        /// A next action, where a leaf shows the fault whole.
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<NextAction>,
    },
    /// It was not run.
    NotRun {
        /// Why not.
        why: NotRun,
    },
}

impl CheckOutcome {
    /// Returns what the check read, where it was run and read something.
    const fn found(&self) -> Option<&Found> {
        match self {
            Self::Passed { found }
            | Self::Failed {
                found,
                fix: _,
                reason: _,
                next: _,
            } => found.as_ref(),
            Self::NotRun { why: _ } => None,
        }
    }
}

/// Why a check was not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotRun {
    /// What it runs on was not given.
    NotGiven,
    /// A check that it rests on did not pass, whether that check failed or was not run itself.
    NotReached,
}

/// One thing that `doctor` looks at, and how it came out. It is published as `DoctorCheck`, since the line's schema publishes another `Check`, one of what a server verifies of a credential.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "DoctorCheck", transform = found_by_id)]
pub struct Check {
    /// Which check.
    id: CheckId,
    /// How it came out.
    #[serde(flatten)]
    outcome: CheckOutcome,
}

/// Adds to what a check found the case of a check that a later build adds, which holds any object.
fn found_later(schema: &mut Schema) {
    if let Some(Value::Array(cases)) = schema.get_mut("anyOf") {
        cases.push(json!({
            "type": "object",
            "title": "DoctorFoundLater",
            "description": "Of a case that a later build adds: what a check that no row of this build names read, under the keys that its row gives (command line §8).",
        }));
    }
}

/// Ties a check's `found` to its `id`, for each check of a row of the table that names keys: the case of its row. A row that names none states nothing of `found`: this build gives it none, and a later build of version 1 may add one, which a reader reads past (command line §3 item 2, versions §2); the `id`, not `found`, tells the rows apart.
fn found_by_id(schema: &mut Schema) {
    let tied: Vec<Value> = (CheckId::ALL.iter())
        .filter_map(|id| {
            let case = id.found_case()?;
            let then = json!({"properties": {"found": {"$ref": format!("#/$defs/DoctorFound/anyOf/{case}")}}});
            Some(json!({"if": {"properties": {"id": {"const": id.name()}}, "required": ["id"]}, "then": then}))
        })
        .collect();
    schema.insert("allOf".to_owned(), json!(tied));
}

/// Why a check, or the list of them, is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAsChecked {
    /// The check holds what another check finds, under keys that its row does not give.
    FoundOfAnother(CheckId),
    /// The list is not every check of the table, each once, in the table's order.
    NotTheTable,
    /// The check was run where its row says it is not, or was not run for a reason that its row does not give (command line §8).
    NotAsRun(CheckId),
}

impl std::fmt::Display for NotAsChecked {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FoundOfAnother(id) => write!(
                formatter,
                "the check `{}` holds what another check finds",
                id.name()
            ),
            Self::NotTheTable => formatter
                .write_str("the checks are not every check of the table, each once, in its order"),
            Self::NotAsRun(id) => write!(
                formatter,
                "the check `{}` was run where its row says it is not, or was not run for a reason that its row does not give",
                id.name()
            ),
        }
    }
}

impl std::error::Error for NotAsChecked {}

impl Check {
    /// Returns the check `id`, which came out as `outcome`.
    ///
    /// # Errors
    ///
    /// [`NotAsChecked::FoundOfAnother`] where the outcome holds what another check finds.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_output::{Check, CheckId, CheckOutcome, Found};
    ///
    /// let found = Some(Found::Credential { principal: "listed:watch".to_owned() });
    /// let check = Check::new(CheckId::Credential, CheckOutcome::Passed { found: found.clone() })?;
    /// assert_eq!(
    ///     serde_json::to_value(&check)?,
    ///     serde_json::json!({"id": "credential", "outcome": "passed", "found": {"principal": "listed:watch"}})
    /// );
    /// assert!(Check::new(CheckId::Space, CheckOutcome::Passed { found }).is_err());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(id: CheckId, outcome: CheckOutcome) -> Result<Self, NotAsChecked> {
        match outcome.found() {
            Some(found) if !id.finds(found) => Err(NotAsChecked::FoundOfAnother(id)),
            Some(_) | None => Ok(Self { id, outcome }),
        }
    }

    /// Returns which check.
    #[must_use]
    pub const fn id(&self) -> CheckId {
        self.id
    }

    /// Returns how it came out.
    #[must_use]
    pub const fn outcome(&self) -> &CheckOutcome {
        &self.outcome
    }
}

/// `doctor`'s checks: every check of the table, in its order, with how many there are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Checks {
    /// How many checks there are.
    count: u32,
    /// The checks, in the order of the table.
    checks: Vec<Check>,
}

impl Checks {
    /// Returns the checks `checks`, which are every check of the table, each once, in its order, each run or not as its row's "Run where" says: one that was run rests on none, or on one that passed; one not run as `not_given` is `settings` or `space`; one not run as `not_reached` rests on one that did not pass.
    ///
    /// # Errors
    ///
    /// [`NotAsChecked::NotTheTable`] where they are not every check of the table in its order, and [`NotAsChecked::NotAsRun`], of the first, where a check was run, or not run, otherwise than its row says.
    pub fn new(checks: Vec<Check>) -> Result<Self, NotAsChecked> {
        let ids: Vec<CheckId> = checks.iter().map(Check::id).collect();
        if ids != CheckId::ALL {
            return Err(NotAsChecked::NotTheTable);
        }
        if let Some(check) = checks.iter().find(|check| !as_run(check, &checks)) {
            return Err(NotAsChecked::NotAsRun(check.id));
        }
        let count = u32::try_from(checks.len()).map_err(|_| NotAsChecked::NotTheTable)?;
        Ok(Self { count, checks })
    }

    /// Returns the checks, in the order of the table.
    #[must_use]
    pub fn checks(&self) -> &[Check] {
        &self.checks
    }

    /// Says which the checks are (command line §8): `doctor`'s result where none failed, and the details of `not_ready` where one did.
    ///
    /// # Errors
    ///
    /// [`NotReady`] where a check failed: the checks are then the details of `not_ready`, and no result.
    pub fn split(self) -> Result<NoneFailed, NotReady> {
        let failed = self.checks.iter().any(|check| match &check.outcome {
            CheckOutcome::Failed {
                found: _,
                fix: _,
                reason: _,
                next: _,
            } => true,
            CheckOutcome::Passed { found: _ } | CheckOutcome::NotRun { why: _ } => false,
        });
        if failed {
            Err(NotReady(self))
        } else {
            Ok(NoneFailed(self))
        }
    }
}

/// Returns whether `check` was run, or not run, as its row says, among `checks`, by the outcome of the check that it rests on.
fn as_run(check: &Check, checks: &[Check]) -> bool {
    let rested = check.id.rests_on().map(|on| {
        checks.iter().any(|other| {
            other.id == on
                && match other.outcome {
                    CheckOutcome::Passed { found: _ } => true,
                    CheckOutcome::Failed {
                        found: _,
                        fix: _,
                        reason: _,
                        next: _,
                    }
                    | CheckOutcome::NotRun { why: _ } => false,
                }
        })
    });
    match check.outcome {
        CheckOutcome::Passed { found: _ }
        | CheckOutcome::Failed {
            found: _,
            fix: _,
            reason: _,
            next: _,
        } => rested != Some(false),
        CheckOutcome::NotRun {
            why: NotRun::NotGiven,
        } => check.id.may_be_not_given(),
        CheckOutcome::NotRun {
            why: NotRun::NotReached,
        } => rested == Some(false),
    }
}

/// The checks of a `doctor` in which none failed: its result (command line §8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct NoneFailed(Checks);

/// The checks of a `doctor` in which one failed, or more: the details of `not_ready` (command line §5, §8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct NotReady(Checks);

impl NoneFailed {
    /// Returns the checks, in the order of the table.
    #[must_use]
    pub fn checks(&self) -> &[Check] {
        self.0.checks()
    }
}

impl NotReady {
    /// Returns the checks, in the order of the table.
    #[must_use]
    pub fn checks(&self) -> &[Check] {
        self.0.checks()
    }
}

impl JsonSchema for NoneFailed {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("NoneFailed")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut schema = Checks::json_schema(generator);
        none_failed(&mut schema);
        schema
    }
}

/// Stated as the checks are, so that the line's schema states the details of `not_ready` as `Checks`.
impl JsonSchema for NotReady {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Checks::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        generator.subschema_for::<Checks>()
    }
}

/// Gives `schema`, the schema of the checks, the sentence of a `doctor` in which none failed, and the clause that says so: no check's `outcome` is `failed`, since where a check fails `doctor` is refused (command line §8), whatever build of version 1 ran it. A check not run as `not_reached` is no fault of a result: where none failed this build gives none, as `server` passed and `space` rests on `credential`, which passed, but a check that a later build adds may rest on one not run as `not_given`, and a reader reads past it.
fn none_failed(schema: &mut Schema) {
    let said = "The checks of a `doctor` in which none failed: its result, of any build of version 1 (command line §7, §8). A reader reads past what a later build adds to it, as it does in the details of `not_ready` (command line §3).";
    schema.insert("description".to_owned(), json!(said));
    if let Some(Value::Object(items)) = schema.pointer_mut("/properties/checks/items") {
        let failed =
            json!({"properties": {"outcome": {"const": "failed"}}, "required": ["outcome"]});
        items.insert("not".to_owned(), failed);
    }
}
