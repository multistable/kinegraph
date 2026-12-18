#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Runs the command that it is given, and once it failed, again, up to three times in
# all. It is for what asks a registry, which drops a request now and then; what judges
# a change is run once. It ends as the last try did.
set -u
for try in 1 2 3; do
  "$@" && exit 0
  ended=$?
  echo "::warning title=try $try of 3 failed::$*"
  [ "$try" = 3 ] || sleep 5
done
exit "$ended"
