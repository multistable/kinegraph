# SPDX-License-Identifier: Apache-2.0
"""A problem: the body of a reply that refuses (API §4).

The model is for reading a problem that a server wrote. A reason's own model, such as a
deployment's refusal or a reason's details, reads past a member that its reason does not hold,
whether another reason holds it or none does, and does not write it back (API §9). `Problem`
holds `details` as the server wrote them, with any member in them.

Written from `contracts/schemas/problem.v1.json`, and never by hand, by:

    uv run --directory python --locked datamodel-codegen --profile problem
"""

from __future__ import annotations

from enum import StrEnum
from typing import Annotated, Literal

from pydantic import Field, JsonValue, RootModel, StringConstraints

from kinegraph.formats.model import Model


class Class(StrEnum):
    """Which of six kinds a reason is, written as a problem's `code`."""

    unauthenticated = "unauthenticated"
    """The client presents a credential, or a good one."""
    not_found = "not_found"
    """The client named something that is not there for it."""
    invalid_input = "invalid_input"
    """The client sent a request that is not written as the server takes it, and mends the request."""
    refused = "refused"
    """The client was understood, and asked for what may not be done as things stand."""
    transient = "transient"
    """The client may make the same request again."""
    generic = "generic"
    """The client met a fault of the server's own."""


class Check(StrEnum):
    """A check of a credential: those of a signed credential in their order (principals §2.1), then that of a listed one (§2.3)."""

    form = "form"
    """The credential is a compact JSON Web Signature of 8 KiB at most. A credential longer than that fails it before anything else of it is read."""
    algorithm = "algorithm"
    """Its header names `RS256` or `ES256`."""
    issuer = "issuer"
    """An identity provider of the settings has its `iss`."""
    key = "key"
    """That identity provider's keys hold one with its `kid`."""
    signature = "signature"
    """The key proves it."""
    audience = "audience"
    """Its `aud` holds the identity provider's audience."""
    expired = "expired"
    """The server's clock is not past its `exp` by more than 30 seconds, and it has an `exp`."""
    early = "early"
    """The server's clock is not short of its `nbf` by more than 30 seconds, where it has one."""
    issued = "issued"
    """The server's clock is not short of its `iat` by more than 30 seconds, and it has an `iat`."""
    claims = "claims"
    """The required claims have the values given, and the claim that names the principal is there, is not empty and holds no U+0000."""
    space = "space"
    """The claim that holds its space is there, and is a space's name."""
    role = "role"
    """The claim that gives its role is there, and one of its values gives one."""
    listed = "listed"
    """The settings list a credential with the SHA-256 of a credential of the listed form."""


class Permission(StrEnum):
    """Leave to do one act (principals §3)."""

    read = "read"
    """Read what the space keeps."""
    plan = "plan"
    """Ask what a deployment would change."""
    start = "start"
    """Start a run by a workflow's name."""
    message = "message"
    """Send a message to a run."""
    stop = "stop"
    """Ask a run to stop."""
    answer = "answer"
    """Answer an approval or a held firing."""
    label = "label"
    """Put a label on a run."""
    deploy = "deploy"
    """Make a deployment."""
    delete = "delete"
    """Delete the record of a run that has ended."""
    work = "work"
    """Take jobs, beat and settle."""
    hand_in = "hand_in"
    """Hand in a provider's events."""


class Role(StrEnum):
    """A named set of permissions. A credential gives at most one in a space (principals §3)."""

    viewer = "viewer"
    """Watches: reads what the space keeps, and asks what a deployment would change."""
    operator = "operator"
    """Also acts on runs: starts, messages, stops, answers and labels them."""
    admin = "admin"
    """Also changes what is live, and deletes the records of runs that have ended."""
    worker = "worker"
    """Does a space's work: takes jobs and hands in a provider's events, and reads nothing."""


class TooLargeDetails(Model):
    """The details of `too_large`."""

    limit_bytes: Annotated[int, Field(ge=0, le=9007199254740991)]
    """The most bytes that the route takes in a body."""


class Found(StrEnum):
    """The kind of value that stands at a position, or `missing` where no value stands, as at a key that a schema requires. It is written as its word, such as `boolean`."""

    null = "null"
    """`null`."""
    boolean = "boolean"
    """`true` or `false`."""
    number = "number"
    """A number, whole or not."""
    string = "string"
    """A string."""
    array = "array"
    """An array."""
    object = "object"
    """An object."""
    missing = "missing"
    """No value at all: a key that is required and not there, or no value where the whole value is meant."""


class Speak(RootModel[int]):
    root: Annotated[int, Field(ge=0, le=4294967295)]


class VersionUnspokenDetails(Model):
    """The details of `version_unspoken`."""

    speaks: list[Speak]
    """The versions of the protocol that the server speaks."""


class StartStep(StrEnum):
    """A step of a start's judging that can refuse it, by the name that starts §2 gives it, in the page's order. The first step, a key that the start carries already, answers with a run and refuses nothing."""

    workflow = "workflow"
    """No workflow of the name is live in the space, the workflow has no trigger that takes a start this way, the start names a trigger that is not one of them, or more than one of them takes it and the start names none (starts §1)."""
    event = "event"
    """The event does not pass the trigger's `event_schema`, or a value's bound (bounds §1)."""
    input = "input"
    """The trigger's `input_mapping` cannot be worked out, or the input does not pass the workflow's `input_schema` or a value's bound (bounds §1)."""


class Violation(Model):
    """Where a value does not pass, what was expected there, and the kind of value that was found."""

    at: Annotated[str, Field(pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) to the position in the value, empty where the whole value is meant, as for a bound. Of a configuration that its kind's type refuses, it is the place that the library's reader names: the fault's own, or the nearest above it that the reader can say, and never a place beside the fault; `found` is said of that place (errors §1)."""
    expected: str
    """What the schema, the bound, the rule or the type expected there, as text. The wording is its writer's own, the engine's or the library's, and never text that a kind's code wrote."""
    found: Found | str
    """The kind of value that was found there, or `missing` where a required key, or the whole value, is not there."""


class DeploymentRefusalLater(Model):
    """Of a case that a later build adds: the members that every case holds."""

    reasons: Annotated[list[JsonValue], Field(min_length=1)]
    stage: str
    """The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2)."""


class Finding(Model):
    """One thing that the check finds wrong in a document, a manifest, a lock file or a scenario, as it reports one: `at`, a JSON Pointer (RFC 6901) into what it is of; `file`, `line` and `column`, where the check read a file; `rule`, the name of what the check found, one of a list that is generated for every client; and `message`, one sentence that says what is wrong, and the mend where a page states one (types §3).

    A finding of a deployment has no file, line or column, since a deployment gives its documents and its manifests in a request (types §3, deployments §2).
    """

    at: Annotated[str, Field(pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) into the document, the manifest, the lock file or the scenario that the finding is of."""
    file: str | None = None
    """The file's name, as the check was given it."""
    line: Annotated[int | None, Field(ge=1, le=4294967295)] = None
    """The line, from 1."""
    column: Annotated[int | None, Field(ge=1, le=4294967295)] = None
    """The column, from 1, in code points."""
    rule: Annotated[str, Field(pattern="^[a-z]+(_[a-z]+)*$")]
    """The name of what the check found, one of a list that is generated for every client, `contracts/rules.json`, each rule with what it means, how it is mended and an example. A later release may add rules, and a reader takes a finding whose rule it does not know by its `at` and its `message`."""
    message: str
    """One sentence that says what is wrong, and the mend where a page states one."""


class DeploymentDocumentRefused(Model):
    """`document_refused`, item 5 of deployments §8: "a document that the check refuses, with the check's findings as the reasons": one reason for each finding."""

    reason: Literal["document_refused"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(max_length=1),
    ]
    """The workflow that the document names, or none where the document states no name that can be read: the schema states none or one, and the writer keeps it."""
    finding: Finding
    """One of the check's findings of the document."""


class DeploymentPlaceholder(Model):
    """`placeholder`, item 6 of deployments §8: "a document that holds a placeholder"."""

    reason: Literal["placeholder"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(max_length=1, min_length=1),
    ]
    """The workflow that the document names: the schema states exactly one, and the writer keeps it."""


class DeploymentAloneReasonLater(Model):
    """Of a case that a later build adds: the members that every case holds."""

    reason: str
    """The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2)."""
    workflows: list[
        Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]
    ]


class DeploymentCalleeNotLive(Model):
    """`callee_not_live`, item 7 of deployments §8: "a call whose callee would not be live, or has no `on_call` trigger"."""

    reason: Literal["callee_not_live"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(min_length=1),
    ]
    """The workflows that the reason is about: the schema states at least one, and the writer keeps it."""


class DeploymentCallerUnfit(Model):
    """`caller_unfit`, item 8 of deployments §8: "a caller that does not fit its callee: in its `arguments`, in a port that is no emit of the callee, in a read that the callee's interface does not type or that does not fit where it goes, or in a message edge whose `receive` is no receive of the callee or whose payload does not fit it"."""

    reason: Literal["caller_unfit"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(min_length=1),
    ]
    """The workflows that the reason is about: the schema states at least one, and the writer keeps it."""


class DeploymentCallPortCap(Model):
    """`call_port_cap`, item 9 of deployments §8: "a call inside a region with a port for an emit whose `cap` is above 1"."""

    reason: Literal["call_port_cap"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(min_length=1),
    ]
    """The workflows that the reason is about: the schema states at least one, and the writer keeps it."""


class DeploymentCallCycle(Model):
    """`call_cycle`, item 10 of deployments §8: "calls that make a cycle"."""

    reason: Literal["call_cycle"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(min_length=1),
    ]
    """The workflows that the reason is about: the schema states at least one, and the writer keeps it."""


class DeploymentSlugTwice(Model):
    """`slug_twice`, item 11 of deployments §8: "two triggers with one slug"."""

    reason: Literal["slug_twice"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(min_length=1),
    ]
    """The workflows that the reason is about: the schema states at least one, and the writer keeps it."""


class DeploymentTogetherReasonLater(Model):
    """Of a case that a later build adds: the members that every case holds."""

    reason: str
    """The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2)."""
    workflows: list[
        Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]
    ]


class SenderUnprovenDetails(Model):
    """The details of `sender_unproven`."""

    step: Annotated[int | None, Field(ge=1, le=4294967295)] = None
    """The number of the step that did not hold, where the proof has steps (starts §4.2)."""


class Problem(Model):
    """The body of a reply that refuses, in the form of RFC 9457."""

    type: Annotated[str, Field(pattern="^/v1/reasons/[a-z]+(_[a-z]+)*$")]
    """The address at which the server answers the reason."""
    status: Annotated[int, Field(ge=400, le=599)]
    """The reply's status."""
    title: str
    """The reason's sentence, which is the same each time."""
    code: Class
    """The reason's class, which says what the client may do."""
    reason: Annotated[str, Field(pattern="^[a-z]+(_[a-z]+)*$")]
    """The fixed name of why the request was refused."""
    details: dict[str, JsonValue]
    """What this refusal says beyond its reason, under the keys that the reason states, and an empty object where it states none."""
    fix: str
    """One sentence that says what the client does next, the same each time for a reason."""


class CredentialRefusedDetails(Model):
    """The details of `credential_refused`."""

    check: Check | str
    """The check that the credential fails. Nothing is said of what was expected, nor of what the credential holds."""


class ForbiddenDetails(Model):
    """The details of `forbidden`."""

    permission: Permission | str
    """The permission that the request needs."""
    role: Role | str | None = None
    """The principal's role in the space. Where a route names no space, it is there only where the credential is for every space."""


class StartRefusal(Model):
    """Why a start was refused: the step that refused it, by the name that starts §2 gives the step, and the violation where there is one (types §2.5). A start that is refused makes no run."""

    step: StartStep | str
    """The step that refused the start."""
    violation: Violation | None = None
    """The violation of the value that the step judged, where it does not pass its schema or a value's bound (types §2.5, bounds §1). It is left out where there is none, as where no workflow of the name is live."""


class DeploymentAloneRefusal(Model):
    """Refused at the second stage, `alone`: each document alone, which the check reads beside the manifests."""

    reasons: Annotated[
        list[DeploymentDocumentRefused | DeploymentPlaceholder | DeploymentAloneReasonLater],
        Field(min_length=1),
    ]
    """Every reason that the stage found."""
    stage: Literal["alone"]


class DeploymentTogetherRefusal(Model):
    """Refused at the third stage, `together`: the workflows together, over what the deployment would leave."""

    reasons: Annotated[
        list[
            DeploymentCalleeNotLive
            | DeploymentCallerUnfit
            | DeploymentCallPortCap
            | DeploymentCallCycle
            | DeploymentSlugTwice
            | DeploymentTogetherReasonLater
        ],
        Field(min_length=1),
    ]
    """Every reason that the stage found."""
    stage: Literal["together"]


class DeploymentNameTwice(Model):
    """`name_twice`, item 1 of deployments §8: "two of the workflows that it states have one name"."""

    reason: Literal["name_twice"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(max_length=1, min_length=1),
    ]
    """The name that two of the workflows have: the schema states exactly one, and the writer keeps it."""


class DeploymentDigestUnknown(Model):
    """`digest_unknown`, item 2 of deployments §8: "a workflow is stated with a digest that is not written as §1 says, or that names no revision of that workflow"."""

    reason: Literal["digest_unknown"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(max_length=1, min_length=1),
    ]
    """The workflow that is stated so: the schema states exactly one, and the writer keeps it."""


class DeploymentManifestUnasked(Model):
    """`manifest_unasked`, item 3 of deployments §8: "a manifest is given of a kind and version that none of the documents it was given names, or of a kind that is kinegraph's own, or two are given of one kind and version"."""

    reason: Literal["manifest_unasked"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(max_length=0),
    ]
    """Empty: the reason is about a manifest, and about no workflow. The schema states none, and the writer keeps it."""
    kind: Annotated[
        str,
        Field(
            pattern="^([a-z][a-z0-9_]*\\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})@[A-Za-z0-9_.-]{1,64}$"
        ),
    ]
    """The manifest's kind with its version, as a node writes them."""


class DeploymentManifestRefused(Model):
    """`manifest_refused`, item 4 of deployments §8: "a manifest that the check refuses", with one of the check's findings."""

    reason: Literal["manifest_refused"]
    workflows: Annotated[
        list[Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]],
        Field(max_length=0),
    ]
    """Empty: the reason is about a manifest, and about no workflow. The schema states none, and the writer keeps it."""
    kind: Annotated[
        str | None,
        Field(
            pattern="^([a-z][a-z0-9_]*\\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})@[A-Za-z0-9_.-]{1,64}$"
        ),
    ] = None
    """The manifest's kind with its version, as a node writes them. It is left out in one case alone: where the manifest states no kind and version that can be read."""
    finding: Finding
    """One of the check's findings of the manifest."""


class DeploymentGivenReasonLater(Model):
    """Of a case that a later build adds: the members that every case holds."""

    reason: str
    """The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2)."""
    workflows: list[
        Annotated[str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+(-[a-z0-9]+)*$")]
    ]


class MalformedDetails(Model):
    """The details of `malformed`, said as a violation says them (types §2.5). They never hold the value."""

    at: Annotated[str, Field(pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) to the position in the body, empty where the whole body is meant."""
    expected: str
    """What the route takes there."""
    found: Found | str | Literal["not JSON"]
    """The kind of value that is there, or `not JSON` where the body is not JSON."""


class DeploymentGivenRefusal(Model):
    """Refused at the first stage, `given`: what the deployment was given, the workflows that it states and the manifests."""

    reasons: Annotated[
        list[
            DeploymentNameTwice
            | DeploymentDigestUnknown
            | DeploymentManifestUnasked
            | DeploymentManifestRefused
            | DeploymentGivenReasonLater
        ],
        Field(min_length=1),
    ]
    """Every reason that the stage found."""
    stage: Literal["given"]


class DeploymentRefusal(
    RootModel[
        DeploymentGivenRefusal
        | DeploymentAloneRefusal
        | DeploymentTogetherRefusal
        | DeploymentRefusalLater
    ]
):
    root: (
        DeploymentGivenRefusal
        | DeploymentAloneRefusal
        | DeploymentTogetherRefusal
        | DeploymentRefusalLater
    )
    """A deployment that is not made: the stage that refused it, which is the last that judged it, and every reason that the stage found (deployments §3, §8). The schema states that there is at least one, of every stage, since the page says it of every refusal, and the writer keeps it."""
