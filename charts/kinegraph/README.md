# The chart

This Helm chart runs one kinegraph server on Kubernetes. kinegraph is not ready for use, and no release of it is published yet. Each push to `main` that changes what the release is built from publishes a development image, `ghcr.io/multistable/kinegraph:dev-<commit>`, which is taken by its digest as [`docs/guide/release.md`](../../docs/guide/release.md) says.

```sh
helm install kinegraph charts/kinegraph --namespace kinegraph \
  --set image.repository=<registry>/<path> --set image.digest=sha256:<digest> \
  --values credentials.yaml
```

The server runs in production mode, and believes the listed credentials of `access.credentials` alone, which `credentials.yaml` gives here. A server in production states where its store is, so the chart's settings name a SQLite store in `/data/kinegraph/store.db`. No value changes that, and the chart mounts no volume for the store. It answers inside the cluster alone, on port 5463 of its Service: the web page at `/`, and what the program says of itself at `/v1/describe`.

The chart is [munus](https://github.com/multistable/munus)'s at `eb1d956e0904efbd6d0225760ed756fecdb49b23`, cut to what the program has today.

## The values

`values.schema.json` refuses any other key.

| Value | Why it is there | Who sets it |
|---|---|---|
| `image.repository`, `image.digest` | Where the cluster pulls the image from, and which image it is. Both are required. No tag is taken, since a tag can be pushed over. | whoever deploys |
| `access.credentials` | The listed credentials that the server believes, and no other: each with its `name`, its `role`, the `space` that it is for or `"*"`, and the SHA-256 of the credential as it is presented, in 64 lower-case hexadecimal digits. At least one is required: a server in production with none does not start. | whoever deploys |
| `resources` | What the pod asks for and may use. Some clusters refuse a pod that states none. | whoever runs the cluster |
| `nodeSelector`, `tolerations` | Which nodes the pod may run on. | whoever runs the cluster |

## What has no value yet

- **The number of replicas.** There is one server.
- **How long a stop takes.** A stopped server serves on for 5 seconds while `/readyz` fails, then lets each call in flight end within 10. Kubernetes waits for 30.
- **The port**, which is 5463. A pod has its own network, so nothing else there can hold that port.
- **A service account, a volume for the store, a network policy, a priority class, and labels or annotations of your own.**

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

The pod meets Kubernetes' `restricted` profile: it runs as the user 65532, drops every capability, cannot gain more, and has the runtime's own seccomp profile. Beyond the profile, its root is read-only, and it mounts no token for the Kubernetes API. The chart makes no Secret: its ConfigMap holds the server's settings, whose credentials are their SHA-256s alone, which prove no one to anything.

## How it is checked

`ci/check.sh` needs Helm and no cluster. It renders the chart with every value set and with the image and a credential alone, and holds that it renders a ConfigMap, a Deployment and a Service and nothing else, that each value is in what is rendered, that the Service is a `ClusterIP`, and that each file of `ci/refused/` is refused for its own fault. It renders the chart with two lists of credentials, and holds that the Deployment carries `checksum/settings` both times and that the two differ, so that a pod whose settings change is started again. It holds the ConfigMap's `settings.toml`, with every value set, to `crates/hosts/kinegraph/tests/kinegraph/chart.toml` byte for byte, which the server's test `settings::the_chart_s_settings_are_read_and_pass` reads as the program reads its settings, so that the settings that the chart writes with those values are ones that the server takes as it starts. And it holds a credential's `name`, `space` and `role` in the schema to the program's own words for a space and a role, in `contracts/schemas/whoami.v1.json`: the chart `ci/words/`, which no one installs, reads both schemas and says where they differ.

The schema holds each credential alone, and compares none with another: two credentials of one name, or of one SHA-256, pass it. The server refuses them as it starts, and the pod never becomes ready.

In CI, the job `cluster` installs the chart in a cluster whose namespace refuses a pod that is not restricted. `ci/pod.jq` then holds the running pod to this page: its one container and its image, the settings' file that it is asked to read and the ConfigMap that it mounts, its port, its probes, how long a stop may take, its user and its security.
