# The chart

This Helm chart runs one kinegraph server on Kubernetes. kinegraph is not ready for use, and no release of it is published yet. Each push to `main` that changes what the release is built from publishes a development image, `ghcr.io/multistable/kinegraph:dev-<commit>`, which is taken by its digest as [`docs/guide/release.md`](../../docs/guide/release.md) says.

```sh
helm install kinegraph charts/kinegraph --namespace kinegraph \
  --set image.repository=<registry>/<path> --set image.digest=sha256:<digest> \
  --values credentials.yaml
```

The server runs in production mode, and believes the listed credentials of `access.credentials` alone, which `credentials.yaml` gives here. Its store is a SQLite file, `/data/kinegraph/store.db`, on a volume of its own (below). It answers inside the cluster alone, on port 5463 of its Service: the web page at `/`, and what the program says of itself at `/v1/describe`.

## The store

The chart's settings keep the store in `/data/kinegraph/store.db`, and no value changes that. `/data` is a volume of the pod's own, a claim that one node mounts, of the size and storage class that `store.volume` gives. Beside the file, SQLite keeps its `-wal` and `-shm` files there.

Before the server starts, the pod's init container `migrate` runs `kinegraph migrate --config /etc/kinegraph/settings.toml`. It makes the store where the volume is empty, moves it forward to the image's version where it is older, and does nothing where it is at that version ([versions](../../docs/spec/versions.md) §3). It prints what it did on one line, which you read with the line below. This page's lines are of a release named `kinegraph` in the namespace `kinegraph`. A release of another name has its objects named after it, as the release's name with `-kinegraph` after it, unless that name holds `kinegraph` already, and its pods carry the label `app.kubernetes.io/instance=<release>`.

```sh
kubectl logs --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --container migrate
```

- On the first install, on an empty volume, the line's `result` is `{"left":<version>}`, with no `found`: the store was made there.
- Each time the server starts again, after `kubectl rollout restart deployment kinegraph --namespace kinegraph`, the line's `result` is `{"left":<version>,"found":<version>}`: the store is the one that the volume kept.
- After an upgrade that starts a new pod, the line's `result` is `{"left":<version>,"found":<version>}`, where `found` is the version before the upgrade, and `left` the image's.

Where `migrate` is refused, the pod does not start. Kubernetes runs `migrate` again, waiting longer each time, and `kubectl get pods --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph` shows the pod's status as `Init:Error`, then as `Init:CrashLoopBackOff`. The line that `migrate` printed names the reason and the fix, and the `kubectl logs` line above shows it.

**One server.** A store is one server's at a time ([local runner](../../docs/spec/local.md) §1), and the server takes no hold on its store that refuses a second. So the chart runs one: `replicas` is 1 while the server runs, and the schema takes no number above it. An upgrade stops the pod before it starts the next one (the Deployment's strategy is `Recreate`), so a rollout never runs two servers on the file. A pod that is deleted outside a rollout, by hand or as its node is drained, is replaced while it is still stopping, so for as long as a stop may take, the next pod can start beside it. Neither the chart nor the server prevents that: to start the server again, use `kubectl rollout restart deployment kinegraph --namespace kinegraph`, which stops the pod first. While no pod runs, nothing is answered.

**The volume outlives the release.** An uninstall leaves the claim `kinegraph`, and `helm install` of the same name finds the store on it. Uninstall with:

```sh
helm uninstall kinegraph --namespace kinegraph
kubectl wait --for=delete pod --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --timeout 90s
```

The first line does not wait for the server to stop, and the second waits until its pod is gone. Install the same name again only once the second has returned, so that the next server does not start beside the one that stops. To remove the store, remove the claim:

```sh
kubectl delete persistentvolumeclaim kinegraph --namespace kinegraph
```

**Before an upgrade, copy the store.** No upgrade moves a store back (versions §5), and the program does not copy a store while it runs. So stop the server by an upgrade that gives `replicas` as 0, with the chart that the release runs now, and wait until its pod is gone, as the second line does. Then copy the volume by your storage's own means, and upgrade with the new chart, with `replicas` at 1 again and what changes:

```sh
helm upgrade kinegraph <the chart that runs now> --namespace kinegraph --reuse-values --set replicas=0 --wait --timeout 90s
kubectl wait --for=delete pod --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --timeout 90s
helm upgrade kinegraph charts/kinegraph --namespace kinegraph --reset-then-reuse-values --set replicas=1 --set image.digest=sha256:<digest> --wait --timeout 90s
```

`--reuse-values` reuses the last release's values, so it is right only with the chart that runs. `--reset-then-reuse-values` takes the new chart's values and lays the release's own over them.

The chart is [munus](https://github.com/multistable/munus)'s at `eb1d956e0904efbd6d0225760ed756fecdb49b23`, cut to what the program has today.

## Deploy a project and run it

A [project](../../docs/spec/project.md) holds the document of a workflow, and the program of a worker that does the work of the project's own kinds. The server carries the workflow's runs. The chart starts no worker: run yours wherever it reaches the Service.

**The credentials.** A credential gives one role ([principals](../../docs/spec/principals.md) §3), and to deploy, to run and to work take three, so the release lists three credentials, each for the one space that the project is deployed to. This is the `credentials.yaml` that the install takes:

```yaml
access:
  credentials:
    # Deploys. No other role may.
    - {name: deployer, role: admin, space: shop, sha256: "<the SHA-256>"}
    # Starts a run, and reads it.
    - {name: starter, role: operator, space: shop, sha256: "<the SHA-256>"}
    # Takes jobs, and reads nothing.
    - {name: worker, role: worker, space: shop, sha256: "<the SHA-256>"}
```

A listed credential is 32 random bytes or more in base64url, with no padding (principals §2.3). These lines make one, in a file that its owner alone reads, and print its SHA-256. Run them for each of the three:

```sh
(umask 077 && head -c 32 /dev/urandom | base64 | tr '+/' '-_' | tr -d '=\n' > deployer.credential)
sha256sum < deployer.credential
```

**The address.** The Service answers inside the cluster alone. This line has it answer on your own machine too, for as long as the line runs and the pod that it found is there:

```sh
kubectl port-forward --namespace kinegraph service/kinegraph 5463:5463
```

**The library.** The project that `kinegraph init` writes names the library that its worker is written with, `kinegraph`, at the program's version. A development build holds the library's wheel ([`docs/guide/release.md`](../../docs/guide/release.md)). Put each build's wheel in a folder of its own, since uv's cache keeps a wheel by its folder and its name, and all builds of one version have one name. Name the folder in the variable `UV_FIND_LINKS`, by its whole path, since uv reads a relative one from the project's folder.

**The run.** With the program `kinegraph` and [uv](https://docs.astral.sh/uv/) on your `PATH`, and with `UV_FIND_LINKS` set for a development build, from the folder of the three files:

```sh
export KINEGRAPH_SERVER=http://127.0.0.1:5463 KINEGRAPH_SPACE=shop
kinegraph init refunds
(cd refunds && KINEGRAPH_CREDENTIAL_FILE=../worker.credential exec uv run worker.py) &
KINEGRAPH_CREDENTIAL_FILE=deployer.credential kinegraph releases deploy refunds
KINEGRAPH_CREDENTIAL_FILE=starter.credential kinegraph runs start refunds --event @refunds/event.json
KINEGRAPH_CREDENTIAL_FILE=starter.credential kinegraph runs wait <run>
```

- `init` writes a new project, whose worker is in Python. `uv run worker.py` is the `command` of its `kinegraph.toml`, and the worker asks the server for jobs until it is told to end.
- `runs start` answers with the run's id, as `result.run`, and `runs wait` takes it. `runs wait` answers once the run has ended, with its record, whose `result.run.status` is `completed`.

## The values

`values.schema.json` refuses any other key.

| Value | Why it is there | Who sets it |
|---|---|---|
| `image.repository`, `image.digest` | Where the cluster pulls the image from, and which image it is. Both are required. No tag is taken, since a tag can be pushed over. | whoever deploys |
| `replicas` | The number of servers: 1, or 0 to stop the server while its volume is copied. The schema takes no other number: a store is one server's at a time ([local runner](../../docs/spec/local.md) §1), and the server does not refuse a second, so the chart runs one. | whoever copies the store |
| `store.volume.size` | The size that the store's claim asks for, as Kubernetes writes a quantity, and more than nothing. `1Gi` unless it is given. | whoever deploys |
| `store.volume.storageClassName` | The storage class of the store's claim, as Kubernetes names one. It must give a volume that one node mounts. Where it is empty, as it is unless it is given, the claim names no class, and the cluster gives it its default. | whoever runs the cluster |
| `access.credentials` | The listed credentials that the server believes, and no other: each with its `name`, its `role`, the `space` that it is for or `"*"`, and the SHA-256 of the credential as it is presented, in 64 lower-case hexadecimal digits. At least one is required: a server in production with none does not start. | whoever deploys |
| `resources` | What the pod asks for and may use. Some clusters refuse a pod that states none. | whoever runs the cluster |
| `nodeSelector`, `tolerations` | Which nodes the pod may run on. | whoever runs the cluster |

## What has no value yet

- **How long a stop takes.** A stopped server serves on for 5 seconds while `/readyz` fails, then lets each call in flight end within 10. Kubernetes waits for 30.
- **The port**, which is 5463. A pod has its own network, so nothing else there can hold that port.
- **A claim made beforehand,** in place of the one that the chart makes.
- **A service account, a network policy, a priority class, and labels or annotations of your own.**

## The probes

The server holds 128 connections at once, and a health check takes one like any other call. A caller has 10 seconds to send the head of a call, and 10 more to send its body. So 128 callers who begin a call and never finish it can keep a health check waiting for up to 20 seconds.

| Probe | Asks | Every | Waits | Acts after |
|---|---|---|---|---|
| Liveness | `/livez` | 30 s | 25 s | 3 failures: the pod is started again |
| Readiness | `/readyz` | 5 s | 25 s | 2 failures: the Service sends it no call |

Each waits 25 seconds, so that 128 such callers fail no probe. Measured in the test cluster for two to four minutes, with each connection opened again as soon as it was closed:

| The callers | The slowest health check |
|---|---|
| 128 that send nothing | 9.0 s |
| 128 that send a head after 9 seconds, and no body | 18.1 s |
| 256 that do the same | 29.0 s |

The pod stayed ready each time, and was never restarted. But the last is longer than a probe waits, so more than 128 callers can have the pod restarted. Nor does the server bound how long a caller takes to read its answer. Callers whom you do not trust need a proxy in front of the server.

A server that answers nothing at all is sent no more calls after a minute at most. It is restarted after two and a half minutes at most: its third failure comes within 115 seconds, and Kubernetes then gives it 30 to stop. Measured once, the two took 53 seconds and 140.

## The pod's security

The pod meets Kubernetes' `restricted` profile: it runs as the user 65532, drops every capability, cannot gain more, and has the runtime's own seccomp profile. Beyond the profile, its root is read-only, and it mounts no token for the Kubernetes API. It writes to two places alone: the store's volume at `/data`, and an empty folder of its own at `/tmp`, where SQLite keeps its temporary files. The pod's `fsGroup` is 65532, so that a volume whose root folder does not have that group and the permissions that Kubernetes expects of it is given to the group before the pod starts, and one whose root has them is left as it is (`OnRootMismatch`): what lies below the root is not looked at then. CI holds that both are set, and that the image's user writes the volume; but the cluster in CI makes each volume open to every user, so the write is proved only on a storage that gives a volume no open mode. The chart makes no Secret: its ConfigMap holds the server's settings, whose credentials are their SHA-256s alone, which prove no one to anything.

## How it is checked

`ci/check.sh` needs Helm and no cluster. It renders the chart with every value set and with the image and a credential alone, and holds that it renders a ConfigMap, a Deployment, a PersistentVolumeClaim and a Service and nothing else, that each value is in what is rendered, that the Service is a `ClusterIP`, that the Deployment's strategy is `Recreate`, that the claim's one access mode is `ReadWriteOnce`, that it carries `helm.sh/resource-policy: keep`, that a class named `true` is written as that text, and that each file of `ci/refused/` is refused for its own fault. It renders the chart with two lists of credentials, and holds that the Deployment carries `checksum/settings` both times and that the two differ, so that a pod whose settings change is started again. It holds the ConfigMap's `settings.toml`, with every value set, to `crates/hosts/kinegraph/tests/kinegraph/chart.toml` byte for byte, which the server's test `settings::the_chart_s_settings_are_read_and_pass` reads as the program reads its settings, so that the settings that the chart writes with those values are ones that the server takes as it starts. And it holds a credential's `name`, `space` and `role` in the schema to the program's own words for a space and a role, in `contracts/schemas/whoami.v1.json`: the chart `ci/words/`, which no one installs, reads both schemas and says where they differ.

The schema holds each credential alone, and compares none with another: two credentials of one name, or of one SHA-256, pass it. The server refuses them as it starts, and the pod never becomes ready.

In CI, the job `cluster` installs the chart in a new cluster, whose namespace refuses a pod that is not restricted. Its steps from the install on are the phases of `ci/cluster.sh`, whose head says how a person runs them against a cluster of their own. `ci/pod.jq` then holds the running pod to this page: its one container and its image, its init container `migrate` with the same image and resources, what each is asked and how `migrate` ended, the settings' file that they read, the ConfigMap, the claim and the folder that they mount, its port, its probes, how long a stop may take, its user, its group and its security. The release lists a credential of the job's own and the three of "Deploy a project and run it", which that section's lines make. Once the pod is held, the job runs the lines of "The run" there, with the worker on the runner. It reaches the Service at the Service's own address, through the cluster's node, and not by `kubectl port-forward`, and it builds the library's wheel from the repository. It holds that the deployment is made, that the run starts, and that the run's status is `completed`.

Last, the job runs the lines of "The store", and holds what each prints:

1. the first install, on an empty volume: the `result` of `migrate`'s line holds no `found`;
2. the server started again by a rollout: `ci/rollout.jq` holds, of every pod that Kubernetes reported while it ran, that two that could run a server were never there at once: a pod counts from its first event until it is deleted or each of its containers has ended, and one that is being deleted and still runs counts; the new pod is held to `ci/pod.jq` once more, `migrate` found the version that the first start left, and the record of the run, read again with `runs read`, is the one that `runs wait` gave;
3. an upgrade with another list of credentials, which starts a new pod: `ci/rollout.jq` holds the same of it, and `migrate` found the same version;
4. the three lines of "Before an upgrade, copy the store", with another list of credentials in place of another image: after the first two, the upgrade to 0 and the wait, no pod of the release is there; the last starts a pod that `ci/pod.jq` passes, and its `migrate` found the same version;
5. an uninstall and the wait for its pod: the claim is still there and is not being deleted, and no pod of the release; an install of the same name: `migrate` found the same version. The job then removes the claim.
