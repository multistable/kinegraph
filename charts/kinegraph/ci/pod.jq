# SPDX-License-Identifier: Apache-2.0
# Prints each thing of the running pod that is not as the chart's `README.md` says,
# and nothing where all of them are. The job `cluster` of `.github/workflows/ci.yml`
# runs it on what `kubectl get pods --output json` prints, with the image that it
# built, named by its digest, as `$image`, in a release named `kinegraph`, which is the
# name of its ConfigMap.

def probe($path; $every; $failures): {
  httpGet: {path: $path, port: "http", scheme: "HTTP"},
  periodSeconds: $every,
  timeoutSeconds: 25,
  successThreshold: 1,
  failureThreshold: $failures
};

def digest: split("@")[1];

if (.items | length) != 1 then
  "the number of pods is \(.items | length), and not 1"
else
  .items[0].spec as $pod
  | $pod.containers[0] as $server
  | .items[0].status.containerStatuses[0] as $runs
  | [
      ["the number of containers", ($pod.containers | length), 1],
      ["the number of init containers", ($pod.initContainers // [] | length), 0],
      ["the image", $server.image, $image],
      ["the digest that runs", ($runs.imageID | digest), ($image | digest)],
      ["what the program is asked", $server.args, ["serve", "--config", "/etc/kinegraph/settings.toml"]],
      ["the port", $server.ports, [{name: "http", containerPort: 5463, protocol: "TCP"}]],
      ["the liveness probe", $server.livenessProbe, probe("/livez"; 30; 3)],
      ["the readiness probe", $server.readinessProbe, probe("/readyz"; 5; 2)],
      ["the startup probe", $server.startupProbe, null],
      ["the hooks", $server.lifecycle, null],
      ["the seconds that a stop may take", $pod.terminationGracePeriodSeconds, 30],
      ["the pod's security", $pod.securityContext, {
        runAsNonRoot: true,
        runAsUser: 65532,
        runAsGroup: 65532,
        seccompProfile: {type: "RuntimeDefault"}
      }],
      ["the container's security", $server.securityContext, {
        allowPrivilegeEscalation: false,
        readOnlyRootFilesystem: true,
        capabilities: {drop: ["ALL"]}
      }],
      ["the user that runs the program", $runs.user.linux.uid, 65532],
      ["whether a token is mounted", $pod.automountServiceAccountToken, false],
      ["the volumes", ($pod.volumes // []), [{name: "settings", configMap: {name: "kinegraph", defaultMode: 420}}]],
      ["what the container mounts", $server.volumeMounts, [{name: "settings", mountPath: "/etc/kinegraph", readOnly: true}]],
      ["the number of restarts", $runs.restartCount, 0]
    ][]
  | select(.[1] != .[2])
  | "\(.[0]): \(.[1] | tojson), and not \(.[2] | tojson)"
end
