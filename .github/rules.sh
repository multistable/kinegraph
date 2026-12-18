#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Holds the rules of `main`, as GitHub's API gives them in the file `$1`, to what the
# repository expects of them: a change arrives by a pull request, after `ci-ok` of
# GitHub Actions passed on it; no push forces `main`, and none deletes it. Each rule
# that is not in force is named. It ends 1 where one is missing, and 0 where none is.
set -eu
missing=$(jq -r '
  def has(type): any(.[]; .type == type);
  def ci_ok: any(.[]; .type == "required_status_checks"
    and any(.parameters.required_status_checks[]; .context == "ci-ok" and .integration_id == 15368));
  (if has("pull_request") then empty else "pull_request: a change arrives by a pull request" end),
  (if ci_ok then empty else "required_status_checks: `ci-ok`, of GitHub Actions, passes first" end),
  (if has("non_fast_forward") then empty else "non_fast_forward: no push forces `main`" end),
  (if has("deletion") then empty else "deletion: no push deletes `main`" end)
' "$1")
[ -n "$missing" ] || exit 0
printf '%s\n' "$missing" | while IFS= read -r rule; do
  echo "::error title=rules of main::The rule \`${rule%%:*}\` is not in force:${rule#*:}. — fix: Put it back in the ruleset of \`main\`, in the repository's settings."
done
exit 1
