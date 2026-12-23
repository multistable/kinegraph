# kinegraph

**A workflow engine for AI agents.**

> **Not ready. Do not use it yet.** kinegraph is being built in the open, and nothing in it is released. Names, formats and commands change without notice, and a package called `kinegraph` on a registry holds only this notice.

A workflow says what happens, in what order, and what to do when a step fails. kinegraph will run them, and is designed for the agents that write them:

- **A workflow is one JSON file.** An agent can read it whole, change it and have it checked, with no server and no login.
- **A step is a function** in Python or Rust.
- **A check names the fault, the line and the fix.**
- **A run survives a crash.** The same workflow runs on a laptop with nothing else installed, on one server, or on Temporal.

Agents and people will start, stop, answer and read runs from the command line, and through the same calls in a web page that ships with the server.

## The name

It comes from Ross Ashby's "kinematic graph", a drawing of a machine as states joined by arrows. Only the name is borrowed: the engine is not modelled on his work.

## Taking part

Open an issue to ask or to propose. [`CONTRIBUTING.md`](CONTRIBUTING.md) says how a change is made, [`SECURITY.md`](SECURITY.md) how to report a vulnerability, and [`GOVERNANCE.md`](GOVERNANCE.md) who decides what.

kinegraph is licensed under [Apache-2.0](LICENSE).
