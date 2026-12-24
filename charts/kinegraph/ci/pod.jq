# SPDX-License-Identifier: Apache-2.0
# Prints each thing of the running pod that is not as the chart's `README.md` says,
# and nothing where all of them are. The job `cluster` of `.github/workflows/ci.yml`
# runs it on what `kubectl get pods --output json` prints, with the image that it
# built, named by its digest, as `$image`, in a release named `kinegraph`, which is the
# name of its ConfigMap and of its claim. Of `fsGroup`, it holds that it is set: on
# the job's cluster a volume is made open to every user, so that the image's user
# writes it proves nothing of `fsGroup`.

def probe($path; $every; $failures): {
  httpGet: {path: $path, port: "http", scheme: "HTTP"},
  periodSeconds: $every,
  timeoutSeconds: 25,
  successThreshold: 1,
  failureThreshold: $failures
};

# The digest of an image named by it, and null where there is no name.
def digest: (. // "") | split("@")[1];

def container_security: {
  allowPrivilegeEscalation: false,
  readOnlyRootFilesystem: true,
  capabilities: {drop: ["ALL"]}
};

def mounts: [
  {name: "settings", mountPath: "/etc/kinegraph", readOnly: true},
  {name: "store", mountPath: "/data"},
  {name: "tmp", mountPath: "/tmp"}
];

if (.items | length) != 1 then
  "the number of pods is \(.items | length), and not 1"
else
  .items[0].spec as $pod
  | $pod.containers[0] as $server
  | ($pod.initContainers // [])[0] as $migrate
  | .items[0].status.containerStatuses[0] as $runs
  | (.items[0].status.initContainerStatuses // [])[0] as $migrated
  | [
      ["the number of containers", ($pod.containers | length), 1],
      ["the number of init containers", ($pod.initContainers // [] | length), 1],
      ["the init container", $migrate.name, "migrate"],
      ["the init container's image", $migrate.image, $image],
      ["the digest that the init container ran", ($migrated.imageID | digest), ($image | digest)],
      ["what the init container asks the program", $migrate.args, ["migrate", "--config", "/etc/kinegraph/settings.toml"]],
      ["the init container's security", $migrate.securityContext, container_security],
      ["what the init container mounts", $migrate.volumeMounts, mounts],
      ["the init container's resources", $migrate.resources, $server.resources],
      ["how the init container ended", $migrated.state.terminated.exitCode, 0],
      ["the number of the init container's restarts", $migrated.restartCount, 0],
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
        fsGroup: 65532,
        fsGroupChangePolicy: "OnRootMismatch",
        seccompProfile: {type: "RuntimeDefault"}
      }],
      ["the container's security", $server.securityContext, container_security],
      ["the user that runs the program", $runs.user.linux.uid, 65532],
      ["whether a token is mounted", $pod.automountServiceAccountToken, false],
      ["the volumes", ($pod.volumes // []), [
        {name: "settings", configMap: {name: "kinegraph", defaultMode: 420}},
        {name: "store", persistentVolumeClaim: {claimName: "kinegraph"}},
        {name: "tmp", emptyDir: {}}
      ]],
      ["what the container mounts", $server.volumeMounts, mounts],
      ["the number of restarts", $runs.restartCount, 0]
    ][]
  | select(.[1] != .[2])
  | "\(.[0]): \(.[1] | tojson), and not \(.[2] | tojson)"
end
