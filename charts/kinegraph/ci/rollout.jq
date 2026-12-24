# SPDX-License-Identifier: Apache-2.0
# Prints each thing of a rollout that is not as the chart's `README.md` says, and
# nothing where all of them are. `rollout.sh` runs it, with `--slurp`, on what
# `kubectl get pods --watch --output-watch-events --output json` printed while a
# rollout ran: an event for each pod that was there as the watch began, and one for
# each change after it.
#
# A pod is there, and may run a server, from its first event until it is `DELETED` or
# its phase is `Succeeded` or `Failed`: then each of its containers has ended. A pod that
# is being deleted and has not ended is still there, since its server serves on while it
# stops. With `Recreate`, the Deployment makes the next pod once the one before it is no
# longer there in this sense, as its own rule for `Recreate` counts a pod.

def ended: .type == "DELETED" or (.object.status.phase | IN("Succeeded", "Failed"));

(reduce .[] as $event ({there: [], most: 0};
  ($event.object.metadata.name) as $pod
  | .there = (.there - [$pod]) + (if $event | ended then [] else [$pod] end)
  | .most = ([.most, (.there | length)] | max)
)) as $seen
| ([.[].object.metadata.name] | unique | length) as $pods
| (if $seen.most > 1 then "\($seen.most) pods were there at once, and not 1" else empty end),
  (if $pods != 2 then "the pods that the rollout saw were \($pods), and not 2: the one before it and the one after it" else empty end)
