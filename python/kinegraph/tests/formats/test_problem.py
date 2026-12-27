# SPDX-License-Identifier: Apache-2.0
"""The models of a problem: that they are what their schema says."""

import json
from pathlib import Path

import jsonschema
import pytest
from generated import Checked, checked
from pydantic import ValidationError
from schemas import definition, validate

from kinegraph.formats import problem

# The models that the generator writes.
MODEL = Path(problem.__file__)


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ("    fix: str", "    mend: str", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed models with the problem's profile,
    first as they are, then with a field renamed.

    Expected behavior:
    - the copy as it is passes;
    - the other fails, and the check leaves it as it was.
    """
    assert checked(tmp_path, MODEL, "problem", there, planted) == Checked(exits=exits, left=True)


@pytest.mark.parametrize(
    "at",
    [
        pytest.param("", id="the-whole-body"),
        pytest.param("/rows/0/a~1b", id="a-pointer"),
        pytest.param("/a\n", id="a-line-feed-inside-a-token"),
    ],
)
def test_a_violation_is_at_a_json_pointer(at: str) -> None:
    """A violation's place is read as a JSON Pointer, a line feed inside a token among them.

    Scenario: a malformed body's details are read with a place each: the whole body, a pointer
    with an escaped slash, and one whose token ends with a line feed, as a token may hold one.

    Expected behavior:
    - each is taken as it is.
    """
    given = {"at": at, "expected": "a number", "found": "string"}

    assert problem.MalformedDetails.model_validate(given).at == at


@pytest.mark.parametrize(
    "at",
    [
        pytest.param("\n", id="a-line-feed-alone"),
        pytest.param("rows", id="no-slash"),
        pytest.param("/a~2", id="an-escape-of-no-form"),
    ],
)
def test_a_place_that_is_not_a_whole_json_pointer_is_refused(at: str) -> None:
    """A violation's place that is not a JSON Pointer, the whole text, is refused.

    Scenario: a malformed body's details are read with a place each: a line feed alone, which
    the pattern read with Python's `re.search` would take, as its `$` matches before a line feed
    that ends the text; a text with no slash first; and an escape of no form.

    Expected behavior:
    - each is refused, as pydantic's `ValidationError`.
    """
    given = {"at": at, "expected": "a number", "found": "string"}

    with pytest.raises(ValidationError):
        problem.MalformedDetails.model_validate(given)


# A finding of the check, as a refusal of a deployment holds one.
FOUND = {"at": "/nodes", "rule": "wrong_form", "message": "Give `nodes` a list of nodes."}

# The workflows of a reason that is about none, and the reasons of a refusal that has none.
NO_WORKFLOW: list[str] = []
NO_REASON: list[dict[str, object]] = []


@pytest.mark.parametrize(
    ("refusal", "case", "reason"),
    [
        pytest.param(
            {"stage": "given", "reasons": [{"reason": "name_twice", "workflows": ["refund"]}]},
            "DeploymentGivenRefusal",
            "DeploymentNameTwice",
            id="name_twice",
        ),
        pytest.param(
            {"stage": "given", "reasons": [{"reason": "digest_unknown", "workflows": ["refund"]}]},
            "DeploymentGivenRefusal",
            "DeploymentDigestUnknown",
            id="digest_unknown",
        ),
        pytest.param(
            {
                "stage": "given",
                "reasons": [
                    {
                        "reason": "manifest_unasked",
                        "workflows": NO_WORKFLOW,
                        "kind": "shop.refund@1",
                    }
                ],
            },
            "DeploymentGivenRefusal",
            "DeploymentManifestUnasked",
            id="manifest_unasked",
        ),
        pytest.param(
            {
                "stage": "given",
                "reasons": [
                    {
                        "reason": "manifest_refused",
                        "workflows": NO_WORKFLOW,
                        "kind": "shop.refund@1",
                        "finding": FOUND,
                    }
                ],
            },
            "DeploymentGivenRefusal",
            "DeploymentManifestRefused",
            id="manifest_refused",
        ),
        pytest.param(
            {
                "stage": "given",
                "reasons": [
                    {"reason": "manifest_refused", "workflows": NO_WORKFLOW, "finding": FOUND}
                ],
            },
            "DeploymentGivenRefusal",
            "DeploymentManifestRefused",
            id="manifest_refused-with-no-kind",
        ),
        pytest.param(
            {
                "stage": "alone",
                "reasons": [
                    {"reason": "document_refused", "workflows": ["refund"], "finding": FOUND}
                ],
            },
            "DeploymentAloneRefusal",
            "DeploymentDocumentRefused",
            id="document_refused",
        ),
        pytest.param(
            {
                "stage": "alone",
                "reasons": [
                    {"reason": "document_refused", "workflows": NO_WORKFLOW, "finding": FOUND}
                ],
            },
            "DeploymentAloneRefusal",
            "DeploymentDocumentRefused",
            id="document_refused-with-no-workflow",
        ),
        pytest.param(
            {"stage": "alone", "reasons": [{"reason": "placeholder", "workflows": ["refund"]}]},
            "DeploymentAloneRefusal",
            "DeploymentPlaceholder",
            id="placeholder",
        ),
        pytest.param(
            {
                "stage": "together",
                "reasons": [{"reason": "callee_not_live", "workflows": ["caller", "callee"]}],
            },
            "DeploymentTogetherRefusal",
            "DeploymentCalleeNotLive",
            id="callee_not_live",
        ),
        pytest.param(
            {
                "stage": "together",
                "reasons": [{"reason": "caller_unfit", "workflows": ["caller", "callee"]}],
            },
            "DeploymentTogetherRefusal",
            "DeploymentCallerUnfit",
            id="caller_unfit",
        ),
        pytest.param(
            {
                "stage": "together",
                "reasons": [{"reason": "call_port_cap", "workflows": ["caller"]}],
            },
            "DeploymentTogetherRefusal",
            "DeploymentCallPortCap",
            id="call_port_cap",
        ),
        pytest.param(
            {
                "stage": "together",
                "reasons": [{"reason": "call_cycle", "workflows": ["caller", "callee"]}],
            },
            "DeploymentTogetherRefusal",
            "DeploymentCallCycle",
            id="call_cycle",
        ),
        pytest.param(
            {
                "stage": "together",
                "reasons": [{"reason": "slug_twice", "workflows": ["caller", "callee"]}],
            },
            "DeploymentTogetherRefusal",
            "DeploymentSlugTwice",
            id="slug_twice",
        ),
    ],
)
def test_each_case_of_a_refusal_is_read_as_its_own_class(
    refusal: dict[str, object], case: str, reason: str
) -> None:
    """Each case of a deployment's refusal is read as the class of its stage and of its reason.

    Scenario: a refusal of each of the eleven reasons, under its own stage, and of
    `manifest_refused` with no kind and `document_refused` with no workflow, is read through
    `DeploymentRefusal`.

    Expected behavior:
    - the refusal is read as its stage's class, and its reason as the reason's class, each named
      with the context's word;
    - written back, it is what was read.
    """
    read = problem.DeploymentRefusal.model_validate(refusal).root

    assert type(read).__name__ == case
    assert [type(each).__name__ for each in read.reasons] == [reason]
    assert json.loads(read.written()) == refusal


def test_a_refusal_with_no_reason_is_refused() -> None:
    """A refusal that holds no reason is not read, since every case of every stage holds one.

    Scenario: a refusal at `given` with no reason is read through `DeploymentRefusal`.

    Expected behavior:
    - it is refused, as pydantic's `ValidationError`.
    """
    with pytest.raises(ValidationError):
        problem.DeploymentRefusal.model_validate({"stage": "given", "reasons": NO_REASON})


@pytest.mark.parametrize(
    "refusal",
    [
        pytest.param(
            {"stage": "given", "reasons": [{"reason": "name_twice", "workflows": NO_WORKFLOW}]},
            id="a-reason-about-no-workflow",
        ),
        pytest.param(
            {
                "stage": "given",
                "reasons": [
                    {"reason": "manifest_unasked", "workflows": ["refund"], "kind": "shop.refund@1"}
                ],
            },
            id="a-manifest-s-reason-about-a-workflow",
        ),
    ],
)
def test_a_known_reason_out_of_form_reads_as_a_later_reason_and_the_schema_refuses_it(
    refusal: dict[str, object],
) -> None:
    """A reason of this build that is not in form reads as its stage's later reason.

    A model does not hold a later case's tag to be none of this build's, so a case that fails its
    own class reads as the later one: the published schema, which requires that tag to be none of
    them, is what refuses it.

    Scenario: a `name_twice` about no workflow, and a `manifest_unasked` about a workflow, are read
    through `DeploymentRefusal`, then judged by the published definition.

    Expected behavior:
    - each is read as a refusal at `given` whose reason is `DeploymentGivenReasonLater`;
    - the published definition refuses each.
    """
    read = problem.DeploymentRefusal.model_validate(refusal).root

    assert type(read).__name__ == "DeploymentGivenRefusal"
    assert [type(each).__name__ for each in read.reasons] == ["DeploymentGivenReasonLater"]
    with pytest.raises(jsonschema.ValidationError):
        validate(refusal, definition("problem.v1.json", "DeploymentRefusal"))


def test_a_reason_that_its_stage_does_not_give_reads_as_the_stage_s_later_reason() -> None:
    """A reason that this build gives at another stage reads as a later reason of its own stage.

    A stage's reasons are a union under the tag `reason`, which a later build may add a case to
    (versions §2), and the case is told by the tag alone.

    Scenario: a `call_cycle`, which this build gives at `together`, at `given` is judged by the
    published definition and read through `DeploymentRefusal`.

    Expected behavior:
    - the published definition takes it;
    - it is read as a refusal at `given` whose reason is `DeploymentGivenReasonLater`.
    """
    refusal = {"stage": "given", "reasons": [{"reason": "call_cycle", "workflows": ["refund"]}]}

    validate(refusal, definition("problem.v1.json", "DeploymentRefusal"))
    read = problem.DeploymentRefusal.model_validate(refusal).root

    assert type(read).__name__ == "DeploymentGivenRefusal"
    assert [type(each).__name__ for each in read.reasons] == ["DeploymentGivenReasonLater"]


def test_a_later_stage_reads_as_the_later_refusal() -> None:
    """A stage that this build does not write reads as the refusal of a later build.

    Scenario: a refusal at `later`, of one reason, is judged by the published definition and read
    through `DeploymentRefusal`.

    Expected behavior:
    - the published definition takes it;
    - it is read as `DeploymentRefusalLater`, which keeps its stage.
    """
    refusal = {"stage": "later", "reasons": [{"reason": "name_lost", "workflows": ["refund"]}]}

    validate(refusal, definition("problem.v1.json", "DeploymentRefusal"))
    read = problem.DeploymentRefusal.model_validate(refusal).root

    assert type(read).__name__ == "DeploymentRefusalLater"
    assert read.stage == "later"


def test_a_member_that_a_reason_does_not_hold_is_read_past() -> None:
    """A member that a reason does not hold, though another reason does, is read past.

    The published schema states no member as refused, since a later server may add one to a
    reason (API §9), so the model reads the reason and leaves the member out.

    Scenario: a `name_twice` that holds a `kind`, which `manifest_unasked` and `manifest_refused`
    state and it does not, is judged by the published schema, then read through
    `DeploymentRefusal` and written back.

    Expected behavior:
    - the published schema takes it;
    - it is read as a `name_twice`;
    - what `written()` gives is the refusal without the `kind`.
    """
    refusal = {
        "stage": "given",
        "reasons": [{"reason": "name_twice", "workflows": ["refund"], "kind": "shop.refund@1"}],
    }

    validate(refusal, definition("problem.v1.json", "DeploymentRefusal"))
    read = problem.DeploymentRefusal.model_validate(refusal).root
    [reason] = read.reasons
    written = json.loads(read.written())

    assert isinstance(reason, problem.DeploymentNameTwice)
    assert written == {
        "stage": "given",
        "reasons": [{"reason": "name_twice", "workflows": ["refund"]}],
    }


def test_a_status_written_with_a_zero_fraction_is_read_as_that_number() -> None:
    """A problem's `status` written `410.0` is read as `410`, as the Rust library reads it.

    Types §2.6 makes `1` and `1.0` the same value.

    Scenario: a problem of `gone`, a reason that a later version could add, is read with its
    `status` written `410.0`, and then `410.5`.

    Expected behavior:
    - `410.0` is read as the number 410;
    - `410.5` is refused, as pydantic's `ValidationError`.
    """
    gone: dict[str, object] = {
        "type": "/v1/reasons/gone",
        "status": 410.0,
        "title": "It is gone.",
        "code": "not_found",
        "reason": "gone",
        "details": {},
        "fix": "Ask for another.",
    }

    read = problem.Problem.model_validate_json(json.dumps(gone))
    assert (read.reason, read.status) == ("gone", 410)
    with pytest.raises(ValidationError):
        problem.Problem.model_validate_json(json.dumps({**gone, "status": 410.5}))
