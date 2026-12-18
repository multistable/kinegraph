#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Says which step of a red job failed, and what to read. It is for a job of shell
# steps, whose own annotation is no more than an exit code.
#
# STEPS holds GitHub's context `steps`, and standard input a line for each step of our
# own: `<the step's id>: <what to read, and what to do>`.
set -eu
lines=$(cat)
failed=$(printf '%s' "$STEPS" | jq --raw-output 'to_entries[] | select(.value.outcome == "failure") | .key')
say() {
  echo "::error title=what to read::$1"
  echo "$1" >> "$GITHUB_STEP_SUMMARY"
}
for step in $failed; do
  say "The step \`$step\` failed. $(printf '%s\n' "$lines" | sed -n "s/^$step: //p")"
done
[ -n "$failed" ] || say "A step that is an action of GitHub's or Docker's failed. Read its log. Where the network failed it, run again."
