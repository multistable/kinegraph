# SPDX-License-Identifier: Apache-2.0
"""A problem: the body of a reply that refuses (API §4).

The model is for reading a problem that a server wrote.

Written from `contracts/schemas/problem.v1.json`, and never by hand, by:

    uv run --directory python --locked datamodel-codegen --profile problem
"""

from __future__ import annotations

from enum import StrEnum
from typing import Annotated, Literal

from pydantic import Field, JsonValue, RootModel

from kinegraph.model import Model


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
    """The required claims have the values given, and the claim that names the principal is there and not empty."""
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

    limit_bytes: Annotated[int, Field(ge=0)]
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
    root: Annotated[int, Field(ge=0)]


class VersionUnspokenDetails(Model):
    """The details of `version_unspoken`."""

    speaks: list[Speak]
    """The versions of the protocol that the server speaks."""


class SenderUnprovenDetails(Model):
    """The details of `sender_unproven`."""

    step: Annotated[int | None, Field(ge=1, le=255)] = None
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

    check: Check
    """The check that the credential fails. Nothing is said of what was expected, nor of what the credential holds."""


class ForbiddenDetails(Model):
    """The details of `forbidden`."""

    permission: Permission
    """The permission that the request needs."""
    role: Role | None = None
    """The principal's role in the space. Where a route names no space, it is there only where the credential is for every space."""


class MalformedDetails(Model):
    """The details of `malformed`, said as a violation says them (types §2.5). They never hold the value."""

    at: Annotated[str, Field(pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) to the position in the body, empty where the whole body is meant."""
    expected: str
    """What the route takes there."""
    found: Found | Literal["not JSON"]
    """The kind of value that is there, or `not JSON` where the body is not JSON."""
