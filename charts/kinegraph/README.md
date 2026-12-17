# The chart

This Helm chart runs one kinegraph server on Kubernetes. kinegraph is not ready for use, and no image of it is published yet.

```sh
helm install kinegraph charts/kinegraph --namespace kinegraph \
  --set image.repository=<registry>/<path> --set image.digest=sha256:<digest>
```

The server answers inside the cluster alone, on port 5463 of its Service: the web page at `/`, and what the program says of itself at `/v1/describe`.

The chart is [munus](https://github.com/multistable/munus)'s at `eb1d956e0904efbd6d0225760ed756fecdb49b23`, cut to what the program has today.

## The values

`values.schema.json` refuses any other key.

| Value | Why it is there | Who sets it |
|---|---|---|
| `image.repository`, `image.digest` | Where the cluster pulls the image from, and which image it is. Both are required. No tag is taken, since a tag can be pushed over. | whoever deploys |
| `resources` | What the pod asks for and may use. Some clusters refuse a pod that states none. | whoever runs the cluster |
| `nodeSelector`, `tolerations` | Which nodes the pod may run on. | whoever runs the cluster |

## What has no value yet

- **The number of replicas.** There is one server.
- **How long a stop takes.** A stopped server serves on for 5 seconds while `/readyz` fails, then lets each call in flight end within 10. Kubernetes waits for 30.
- **The port**, which is 5463. A pod has its own network, so nothing else there can hold that port.
- **A service account, a store, a network policy, a priority class, and labels or annotations of your own.**

## The probes

The server holds 128 connections at once, and a health check takes one like any other call. A connection that asks nothing is closed after 10 seconds. So 128 idle callers, who connect and say nothing, keep a health check waiting for up to 10 seconds.

| Probe | Asks | Every | Waits | Acts after |
|---|---|---|---|---|
| Liveness | `/livez` | 20 s | 15 s | 3 failures: the pod is started again |
| Readiness | `/readyz` | 5 s | 15 s | 2 failures: the Service sends it no call |

Each waits 15 seconds, so that 128 idle callers fail no probe. Measured for two minutes in the test cluster, with the 128 connections opened again as soon as they were closed:

| Probes | The slowest health check | The pod |
|---|---|---|
| As above | 9.5 s | stayed ready, and was never restarted |
| Waiting 2 s, liveness every 10 s | 19 s | was restarted three times |

More idle callers than that wait for their turn, and a health check waits behind them. With 256 one took 19.5 seconds, longer than a probe waits, so enough of them can still have the pod restarted. Callers whom you do not trust need a proxy in front of the server.

A server that answers nothing at all is restarted after about a minute.

## The pod's security

The pod meets Kubernetes' `restricted` profile: it runs as the user 65532, drops every capability, cannot gain more, and has the runtime's own seccomp profile. Beyond the profile, its root is read-only, and it mounts no token for the Kubernetes API. The chart makes no Secret.

## How it is checked

`ci/check.sh` needs Helm and no cluster. It renders the chart with `ci/default-values.yaml`, and holds that each file of `ci/refused/` is refused for its own fault. In CI, the job `cluster` installs the chart in a cluster whose namespace refuses a pod that is not restricted, and holds the running pod to the rest of this page.
