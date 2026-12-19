# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# 671a23c3ec720c92c389a290ec361e584e57cd76, by The munus Authors, without its
# required reviewer and its approvals: the reviewer is the environment's own
# setting, which GitHub enforces while it is there.
# /// script
# requires-python = ">=3.11"
# ///
"""Reads the environment `release` as GitHub holds it, at the moment a job
publishes, and refuses unless it admits the branch `main` alone and lets no
administrator bypass it. An answer that cannot be read is refused.

- `gate.py` asks GitHub, through `gh api`, for the environment of the
  repository `$GITHUB_REPOSITORY` and its branch policies; the job needs
  `actions: read`. It prints one line for each refusal and exits 1.
- `gate.py check` runs a case for each condition on recorded answers;
  `package.py check` runs them too.

The standard library only.
"""

import json
import os
import shutil
import subprocess
import sys
from typing import TypeGuard

ENVIRONMENT = "release"
BRANCH = "main"


def is_object(answer: object) -> TypeGuard[dict[str, object]]:
    """Whether `answer` is a JSON object, whose keys are text."""
    return isinstance(answer, dict)


def is_array(answer: object) -> TypeGuard[list[object]]:
    """Whether `answer` is a JSON array."""
    return isinstance(answer, list)


def field(answer: object, name: str) -> object:
    """The field `name` of a JSON object, or `None` where the answer is no object."""
    return answer.get(name) if is_object(answer) else None


def named(policies: object) -> list[tuple[str, str]]:
    """Each branch policy as its type and its name."""
    listed = field(policies, "branch_policies")
    found = listed if is_array(listed) else []
    return sorted((str(field(p, "type")), str(field(p, "name"))) for p in found)


def refusals(environment: object, policies: object) -> list[str]:
    """Each way the environment's answer, and its branch policies', admit more
    than `main`; `None` is an answer that could not be read."""
    if environment is None:
        return [f"the environment `{ENVIRONMENT}` cannot be read, or does not exist"]
    found: list[str] = []
    branches = field(environment, "deployment_branch_policy")
    chosen = field(branches, "custom_branch_policies") is True
    if not chosen or field(branches, "protected_branches") is not False:
        found.append(f"its deployments are not limited to chosen branches (`{BRANCH}` alone)")
    elif policies is None:
        found.append("its branch policies cannot be read")
    elif named(policies) != [("branch", BRANCH)]:
        found.append(f"its branch policies are {named(policies)}, and `{BRANCH}` alone is allowed")
    if field(environment, "can_admins_bypass") is not False:
        found.append("administrators may bypass it, or it does not say they may not")
    return found


def cases() -> bool:
    """A case for each condition, on recorded answers: the gate passes an
    environment that holds every condition, and refuses each answer that
    breaks one. Prints one line a case, and says whether all passed."""
    branches = {"protected_branches": False, "custom_branch_policies": True}
    gate = {"deployment_branch_policy": branches, "can_admins_bypass": False}
    main_only = [{"type": "branch", "name": BRANCH}]

    def refused(words: str, environment: object = gate, policies: object = None) -> bool:
        policies = {"branch_policies": main_only} if policies is None else policies
        return any(words in refusal for refusal in refusals(environment, policies))

    def without(name: str) -> dict[str, object]:
        return {k: v for k, v in gate.items() if k != name}

    def other(kind: str, name: str) -> list[dict[str, str]]:
        return [{"type": kind, "name": name}]

    protected = {"protected_branches": True, "custom_branch_policies": False}
    found = [
        ("an environment that holds every condition passes", refused("") is False),
        ("an environment that cannot be read is refused", refused("cannot be read", None)),
        (
            "deployments from protected branches, not chosen ones, are refused",
            refused("not limited", {**gate, "deployment_branch_policy": protected}),
        ),
        (
            "deployments from every branch are refused",
            refused("not limited", {**gate, "deployment_branch_policy": None}),
        ),
        ("branch policies that cannot be read are refused", unreadable_policies(gate)),
        (
            "a branch beside main is refused",
            refused("alone", policies={"branch_policies": main_only + other("branch", "x")}),
        ),
        ("no branch at all is refused", refused("alone", policies={"branch_policies": []})),
        (
            "a tag named main, not the branch, is refused",
            refused("alone", policies={"branch_policies": other("tag", BRANCH)}),
        ),
        (
            "administrators who may bypass it are refused",
            refused("may bypass", {**gate, "can_admins_bypass": True}),
        ),
        (
            "an answer silent on administrators is refused",
            refused("may bypass", without("can_admins_bypass")),
        ),
    ]
    for what, passed in found:
        print(("pass: " if passed else "FAIL: ") + what)
    return all(passed for _, passed in found)


def unreadable_policies(gate: object) -> bool:
    """Whether branch policies that cannot be read are refused."""
    return any("cannot be read" in refusal for refusal in refusals(gate, None))


def ask(path: str) -> object:
    """GitHub's answer at `path`, or `None` where it cannot be read."""
    gh = shutil.which("gh") or "gh"
    answer = subprocess.run([gh, "api", path], capture_output=True, text=True, check=False)
    if answer.returncode != 0:
        print(f"gate.py: `gh api {path}` failed: {answer.stderr.strip()}", file=sys.stderr)
        return None
    return json.loads(answer.stdout)


def main() -> None:
    """Does what the command line asks for."""
    args = sys.argv[1:]
    if args == ["check"]:
        sys.exit(0 if cases() else 1)
    if args:
        sys.exit("Usage: gate.py [check]")
    base = f"repos/{os.environ['GITHUB_REPOSITORY']}/environments/{ENVIRONMENT}"
    environment = ask(base)
    policies = ask(f"{base}/deployment-branch-policies") if environment is not None else None
    found = refusals(environment, policies)
    for refusal in found:
        print(f"gate.py: the environment `{ENVIRONMENT}` admits more than `{BRANCH}`: {refusal}.")
    if found:
        sys.exit(1)
    print(f"gate.py: the environment `{ENVIRONMENT}` admits `{BRANCH}` alone, and no bypass.")


if __name__ == "__main__":
    main()
