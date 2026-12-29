// SPDX-License-Identifier: Apache-2.0
//! releases' tables: their names in the store's schema, and the two moves that make them, whose texts are a stored format: a store that a move has moved is never moved by it again, so no text here changes once a build has made a store by it, and a change of a table is a move of its own.

use postgres::Schema;

/// The names of releases' ten tables, each with the store's schema, as a statement writes it.
#[derive(Clone, Debug)]
pub(crate) struct Names {
    /// Each deployment kept, by its space and its number.
    pub(crate) deployments: String,
    /// Each revision kept, with its document's text.
    pub(crate) revisions: String,
    /// Each manifest's text of a revision, by its place.
    pub(crate) manifests: String,
    /// The live revision of each workflow.
    pub(crate) live: String,
    /// Who made each deployment, when, and whether it pruned.
    pub(crate) made: String,
    /// Each label of a deployment.
    pub(crate) labels: String,
    /// The evidence of a deployment given some.
    pub(crate) evidence: String,
    /// Each change of a deployment, by its workflow, with its word.
    pub(crate) changes: String,
    /// The revision live after each change of `added` or `changed`.
    pub(crate) changed_to: String,
    /// Each name of what differs in a change of `changed`.
    pub(crate) differs: String,
}

impl Names {
    /// Returns the names of releases' tables in `schema`.
    pub(crate) fn in_schema(schema: &Schema) -> Self {
        Self {
            deployments: schema.table("releases_deployments"),
            revisions: schema.table("releases_revisions"),
            manifests: schema.table("releases_manifests"),
            live: schema.table("releases_live"),
            made: schema.table("releases_made"),
            labels: schema.table("releases_labels"),
            evidence: schema.table("releases_evidence"),
            changes: schema.table("releases_changes"),
            changed_to: schema.table("releases_changed_to"),
            differs: schema.table("releases_differs"),
        }
    }
}

/// Returns releases' first move for a store in `schema`: the text of the statements that make its first four tables, as the crate's head describes them.
#[must_use]
pub fn make_tables(schema: &Schema) -> String {
    let names = Names::in_schema(schema);
    format!(
        r#"
CREATE TABLE {deployments} (
    space text COLLATE "C" NOT NULL,
    number bigint NOT NULL CHECK (number BETWEEN 1 AND 4294967295),
    PRIMARY KEY (space, number)
);

CREATE TABLE {revisions} (
    space text COLLATE "C" NOT NULL,
    workflow text COLLATE "C" NOT NULL,
    digest text COLLATE "C" NOT NULL CHECK (digest ~ '^sha256:[0-9a-f]{{64}}$'),
    document text NOT NULL,
    PRIMARY KEY (space, workflow, digest)
);

CREATE TABLE {manifests} (
    space text COLLATE "C" NOT NULL,
    workflow text COLLATE "C" NOT NULL,
    digest text COLLATE "C" NOT NULL,
    place bigint NOT NULL CHECK (place >= 0),
    manifest text NOT NULL,
    PRIMARY KEY (space, workflow, digest, place),
    FOREIGN KEY (space, workflow, digest) REFERENCES {revisions} (space, workflow, digest)
);

CREATE TABLE {live} (
    space text COLLATE "C" NOT NULL,
    workflow text COLLATE "C" NOT NULL,
    digest text COLLATE "C" NOT NULL,
    PRIMARY KEY (space, workflow),
    FOREIGN KEY (space, workflow, digest) REFERENCES {revisions} (space, workflow, digest)
);
"#,
        deployments = names.deployments,
        revisions = names.revisions,
        manifests = names.manifests,
        live = names.live,
    )
}

/// Returns releases' second move for a store in `schema`: the text of the statements that make the six tables that keep each deployment whole, as the crate's head describes them. It comes after [`make_tables`]'s in a host's list of moves.
#[must_use]
pub fn keep_deployments(schema: &Schema) -> String {
    let names = Names::in_schema(schema);
    format!(
        r#"
CREATE TABLE {made} (
    space text COLLATE "C" NOT NULL,
    number bigint NOT NULL,
    made_by text NOT NULL,
    made_at text NOT NULL,
    prune boolean NOT NULL,
    PRIMARY KEY (space, number),
    FOREIGN KEY (space, number) REFERENCES {deployments} (space, number)
);

CREATE TABLE {labels} (
    space text COLLATE "C" NOT NULL,
    number bigint NOT NULL,
    name text COLLATE "C" NOT NULL,
    text text NOT NULL,
    PRIMARY KEY (space, number, name),
    FOREIGN KEY (space, number) REFERENCES {made} (space, number)
);

CREATE TABLE {evidence} (
    space text COLLATE "C" NOT NULL,
    number bigint NOT NULL,
    evidence text NOT NULL,
    PRIMARY KEY (space, number),
    FOREIGN KEY (space, number) REFERENCES {made} (space, number)
);

CREATE TABLE {changes} (
    space text COLLATE "C" NOT NULL,
    number bigint NOT NULL,
    workflow text COLLATE "C" NOT NULL,
    change text NOT NULL CHECK (change IN ('added', 'retired', 'changed')),
    PRIMARY KEY (space, number, workflow),
    FOREIGN KEY (space, number) REFERENCES {made} (space, number)
);

CREATE TABLE {changed_to} (
    space text COLLATE "C" NOT NULL,
    number bigint NOT NULL,
    workflow text COLLATE "C" NOT NULL,
    digest text COLLATE "C" NOT NULL,
    PRIMARY KEY (space, number, workflow),
    FOREIGN KEY (space, number, workflow) REFERENCES {changes} (space, number, workflow),
    FOREIGN KEY (space, workflow, digest) REFERENCES {revisions} (space, workflow, digest)
);

CREATE TABLE {differs} (
    space text COLLATE "C" NOT NULL,
    number bigint NOT NULL,
    workflow text COLLATE "C" NOT NULL,
    list text COLLATE "C" NOT NULL CHECK (list IN ('nodes', 'fields', 'kinds')),
    place bigint NOT NULL CHECK (place >= 0),
    name text NOT NULL,
    PRIMARY KEY (space, number, workflow, list, place),
    FOREIGN KEY (space, number, workflow) REFERENCES {changes} (space, number, workflow)
);
"#,
        deployments = names.deployments,
        revisions = names.revisions,
        made = names.made,
        labels = names.labels,
        evidence = names.evidence,
        changes = names.changes,
        changed_to = names.changed_to,
        differs = names.differs,
    )
}
