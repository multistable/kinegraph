# SPDX-License-Identifier: Apache-2.0
# Prints each thing of a rollout that is not as the chart's `README.md` says, and
# nothing where all of them are. The job `cluster` of `.github/workflows/ci.yml` runs
# it, with `--slurp`, on what `kubectl get pods --watch --output-watch-events --output
# json` printed while an upgrade ran: an event for each pod that was there as the
# watch began, and one for each change after it.
#
# A pod is there from its first event until it is `DELETED`: one that is stopping
# still runs its server. With `Recreate`, the one pod is gone before the next is made.

(reduce .[] as $event ({there: [], most: 0};
  ($event.object.metadata.name) as $pod
  | .there = (.there - [$pod]) + (if $event.type == "DELETED" then [] else [$pod] end)
  | .most = ([.most, (.there | length)] | max)
)) as $seen
| ([.[].object.metadata.name] | unique | length) as $pods
| (if $seen.most > 1 then "\($seen.most) pods were there at once, and not 1" else empty end),
  (if $pods != 2 then "the pods that the upgrade saw were \($pods), and not 2: the one before it and the one after it" else empty end)
