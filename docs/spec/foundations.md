# Foundations

What kinegraph's engine is, said once: the model in nine statements, the rules that the statements leave open, what two runs must agree on to count as the same, the laws that must always be true, the words, and where the ideas come from. Every other page of the specification builds on this one, and each word has one meaning in all of them.

## 1. The model

**1. A run is a state machine driven by what arrives.** An *occurrence* is something that happened to a run: it started, an attempt settled, a timer fired, a message came. The machine is one function, `apply(state, occurrence)`. It gives the next state and the *commands*, which are what the machine asks a runner to do. It reads nothing else: even the time is passed to it.

**2. The state is a fold.** A run's state is what applying its occurrences in order, from the start, gives. It is one value: what admits an emission and what makes a node ready read the same thing. A *snapshot* is a saved point on the way. It belongs to the *edition*, the version of the engine's rules, that made it.

**3. What is recorded is what arrived.** A runner keeps the occurrences in the order in which they arrived, and `apply` works everything else out again. So `apply` gives the same answer every time, and a run keeps one edition from its start.

**4. A workflow is an acyclic graph of nodes with ports, and data moves as tagged tokens.** A *node* is a step written in the graph, and a *port* is a named output of a node. A *firing* is one piece of work at a node. An *emission* is one output of a firing on one port, and a *token* is an emission that the machine accepted. Every token is kept in one log. A *tag* tells one item's work from another's, and a node fires at most once for each tag. The *root tag* marks what happens once.

**5. Every edge settles to one of three states:** taken, not taken, or failed. A branch that is not taken tells its successors so. A *join* is the rule by which a node decides, from its in-edges, whether to fire: it waits until each in-edge has a state, and then its answer is a lookup in a table.

**6. What may fire is worked out from the state.** There is no queue of work. A run halts when it is quiet: nothing can fire, nothing is in flight, and nothing can still emit.

**7. A failure is a fact about a firing.** A firing's *phase* says where it is in its life. A run's status is worked out from its state, and is never a latch kept beside it.

**8. A workflow's interface is worked out from its graph:** what it takes in, what it emits, the messages it receives and what it returns. Whether two workflows fit each other is a rule about who writes and who reads.

**9. Messages are a second relation, outside the graph.** A message gates no node and takes no part in a join. A receive is a mailbox: every arrival gets one verdict, and a refusal is recorded, never raised.

## 2. The rules that the statements leave open

### 2.1 Tags and regions

A tag is made in three places: a map makes one for each item, a port that may fire more than once makes one for each emission, and a receive makes one for each message it admits. The nodes that such tags reach are a *region*, and they fire once for each of its tags. A collect closes a map's region. Everything else is the *root region*, and fires under the root tag.

A join reads each in-edge by where its source stands:

- a source in the root region has one firing, and a node in any region reads it under every tag;
- a source in the same region is read under the same tag;
- a source in another region reads as not taken, and never makes the join wait.

A node that a region's tags reach is in that region, so no edge leaves a region, except through the collect that closes a map's. No region stands inside another: inside a region the check refuses a map, and a node with a port that fires more than once. It also refuses a join that needs its in-edges to agree, `all_success` or `all_failed`, where they come from two regions, since under any one tag only one of them settles as the join needs.

### 2.2 Edges and joins

An edge is *taken* when its source succeeded, the port it leaves is active and its guard holds. It is *failed* when its source failed and no edge of the source answers the failure, or when its source was itself stopped by a failure upstream. In every other settled case it is *not taken*: its source was skipped or cancelled, its port was not active, or its guard was false. A failed source with an edge on its `error` port takes that edge and leaves its others not taken.

A node names one of six joins: `all_success`, which is the default, `none_failed_min_one_success`, `all_done`, `any_success`, `any_failed` and `all_failed`. Each waits for every in-edge to settle before it answers. A join that is not satisfied settles its node as `upstream_failed` if any in-edge failed, and as `skipped` otherwise (§2.3 lists the phases).

A *guard* is a condition that is true or false. One that cannot be evaluated is neither: it fails the node it guards. A node's own guard fails that node, an edge's guard fails the edge's target, and a choice's guard fails the choice. A message edge guards no node, so there the message is not sent, and its receipt says why.

### 2.3 Phases and statuses

A firing's phase is one of seven: `pending`, `running`, and the five settled ones, `succeeded`, `failed`, `skipped`, `upstream_failed` and `cancelled`. A settled firing never changes.

A run's status is `pending`, `running`, or one of three final ones that the machine works out: `completed`, `failed` and `cancelled`. Two more are not the machine's: `terminated` and `timed_out` are written by whoever observes that a run was ended from outside it.

When a run ends, each firing that is still pending is settled as skipped, and each that is still running as failed.

### 2.4 Order

The outcome of a run does not depend on the order in which independent occurrences arrive (law 7). These pairs are not independent. For each, the order in which the runner recorded the two decides:

| The pair | What the order decides |
|---|---|
| A collect's deadline and a late item | The item first: it is counted. The deadline first: the item's place is cancelled |
| Two emissions at a port that fires once, or two messages at a receive that takes one | The first is taken, and the second is refused |
| Two emissions at a port that is one short of its cap | The first is taken, and the second stops its emitter |
| A firing's closing emission and another emission of that firing | The closing one first: the other is refused. The other first: both are taken |
| Two items of a map that limits how many run at once | Which starts first. Both run, and the results are the same |
| Two requests to stop one run | The first is the one kept |

A message sent to a run that has ended is not delivered, and its receipt says so.

The commands that one step asks for are in a stated order too: firings under the root tag in the order of the document's nodes, then firings under other tags, by the order of their tokens and then of the nodes, then collects. That order is part of the contract, and all three runners keep it.

### 2.5 Messages

Messages are delivered in the order in which the runner recorded them. Each arrival is given the first verdict that applies:

1. the run has no such receive;
2. the payload does not fit the receive's schema;
3. it is a duplicate: an arrival with its id was admitted before;
4. the receive takes one message, and has taken it;
5. the receive is at its cap;
6. it is admitted.

An arrival at a run that has been asked to stop is refused as that, before any of the six.

A receive stands in the root region. One that admits nothing has no firing, and holds no run open: a run does not wait for a message that may never come. A message sent along a message edge to a node inside a region goes under the sender's tag.

### 2.6 Bounds

The graph has no cycle. One firing emits on one port up to that port's cap, which is 500 unless the node says otherwise. A map takes items up to its cap, which is 500 unless it says otherwise. Calls nest at most 5 deep. A run's record of occurrences is cut at a fixed size, where the run goes on from a snapshot.

These bound the work of a run, and not how long it lasts: a run waits for as long as something it names is still live.

## 3. What two runs must agree on

Two engines, or two runners, give *the same* run when these observations are equal:

- the run's final status, its error code and its output;
- each firing's node, tag, phase, active ports and payload, after secrets are withheld;
- the commands with their keys, in order;
- each message's verdict.

An id that is made at random is replaced by the order in which it was first seen. Times and the wording of messages are not compared.

## 4. Laws

A law is a sentence that must be true of every run. The machine is not built yet, so no law has its holder. The last column says what kind of thing will hold it, and the change that builds a holder names it in this table.

| | Law | Its holder, to come |
|---|---|---|
| L1 | **Same in, same out.** `apply` reads no clock, no random source and no network: the same state and occurrence always give the same state and commands | the types, and a suite of properties |
| L2 | **Replay equals live.** Applying a run's occurrences from the start gives its state, and so does a snapshot with the occurrences that came after it | a suite of properties, and a stop at every step of each runner that keeps state |
| L3 | **Forward only.** The log of tokens only grows. A firing's phase never moves back: from pending, through running or not, to one settled phase | a suite of properties |
| L4 | **A duplicate changes nothing.** An occurrence that was already applied leaves every firing and token as it was, and asks for no command | a suite of properties |
| L5 | **At most once.** A node fires at most once for each tag. A port that fires once takes one emission of a firing, a closed firing takes none, and a port at its cap takes none and stops its emitter. Where more than one refusal applies, the first of this order is given: no such emitter, no such port, a payload that does not fit, a duplicate, a closed firing, a port that has fired its once, a port at its cap | a suite of properties |
| L6 | **Fit.** A recorded payload fits the schema that the checked graph gives its port | one check when running, and a suite of properties |
| L7 | **Independence.** Two independent occurrences give the same state and the same commands in either order. §2.4 lists the pairs that are not independent | a suite of properties |
| L8 | **A join is local and total.** Its answer depends only on one state for each in-edge, and every combination of states has an answer | the types, and a test of every combination up to four in-edges |
| L9 | **No silent stall.** A run is final, or it waits on something named: a timer, a message, an approval, a held step, a job, a process or a called run. A run that is quiet while a firing is unsettled has stalled, in whichever region, and ends as a failure that says so | a suite of properties over generated graphs |
| L10 | **Nothing left open.** In a final run every firing is settled | a suite of properties |
| L11 | **Status is worked out.** Working a run's status out again from its state gives the status that is stored, for every status that is the machine's | one function, and a suite of properties |
| L12 | **Regions agree.** A node that the check places in a region fires only under that region's tags, and one that it places in the root region only under the root tag | a suite of properties over generated graphs |
| L13 | **One behaviour on every runner.** The rehearsal, the local runner and the Temporal runner give the same observations for the same graph, input and occurrences | the runners' shared suite |
| L14 | **Replacement.** On the recorded answers of the engine that kinegraph replaces, this engine gives the same observations, apart from the differences that are listed with their reasons | the recorded answers |
| L15 | **Round trip.** A document that is written and read back is itself. The canonical form of a canonical form is itself. Converting a converted document changes nothing | a suite of properties |
| L16 | **References.** A reference is legal exactly when it names an ancestor of the node that holds it, and a graph has no cycle | a suite of properties |
| L17 | **No secret value.** No state, command or record holds a secret's value: the machine holds names alone | the types, and a suite of properties |
| L18 | **Fit follows direction.** Where the check says that one type fits another, every value of the first passes the second's check when running | a suite of properties over generated pairs of schemas |

## 5. Words

Each word has one meaning in the specification. A word that a later page owns is defined there.

| Word | Meaning |
|---|---|
| **graph** | a workflow's nodes and edges, as its document states them |
| **node** | a step written in a graph. Always the written thing: the work at a node is a firing |
| **edge** | a dependency from one node's port to another node |
| **port** | a named output of a node |
| **join** | the rule by which a node decides from its in-edges whether to fire |
| **guard** | a condition, true or false, on a node, an edge, a choice or a message |
| **region** | the nodes that fire once for each tag of one map, port or receive |
| **run** | one real execution of a workflow |
| **firing** | one piece of work at a node, in a run, under one tag |
| **emission** | one output of a firing on one port |
| **token** | an emission that the machine accepted: its id, port, tag and payload |
| **tag** | what tells one item's firings from another's |
| **phase** | where a firing is in its life |
| **occurrence** | something that happened to a run, which the machine takes in |
| **command** | something the machine asks a runner to do |
| **runner** | what carries out the machine's commands and keeps its occurrences |
| **edition** | the version of the engine's rules that a run keeps |
| **law** | a sentence that must be true of every run, with what holds it |

Never said, with what is said in its place:

| Not said | Said |
|---|---|
| marking | the state |
| place, transition | port, node |
| wave | region, or a step of the machine |
| token game, coloured Petri net | tagged-token dataflow |
| soundness, proper completion | the stall of law 9 |
| liveness | a node fires at most once for each tag |
| confluence | independent occurrences give the same result (law 7) |
| substitution transition, socket | a call node, a port that a caller reads |
| accordance | fit |

## 6. Where the ideas come from

The engine is modelled on none of these as a whole. Each row says what was taken and what was not.

| Idea here | From | Taken, and not taken |
|---|---|---|
| Tokens carry tags, and a node fires once for each tag | Tagged-token dataflow: Arvind and Nikhil, "Executing a Program on the MIT Tagged-Token Dataflow Architecture", IEEE Transactions on Computers, 1990 | The tag, which keeps one item's work apart from another's. Not a tag inside a tag, not the hardware, and not streams without end |
| A branch that is not taken tells its successors | Dead-path elimination, as workflow languages such as WS-BPEL name it | The three states of an edge |
| The joins | Apache Airflow's trigger rules | Four names: `all_success`, `all_failed`, `all_done` and `none_failed_min_one_success`. Airflow's `one_success` and `one_failed` answer as soon as one input does. Ours wait for every input, and are named `any_success` and `any_failed` to say so |
| One function decides, and the state is a fold | Jérémie Chassaing, "Functional Event Sourcing Decider", 2021 | `decide`, `evolve` and a first state, joined here into `apply` |
| Who is told when a process ends, and who ends with it | Erlang and OTP: links and monitors | The two ways to attach to a process |
| Regions are worked out before a run | Forward dataflow analysis, of the family of Kildall's and of Kam and Ullman's frameworks | One analysis over the graph, of what may reach a node |
| Messages stand outside the graph | BPMN, where a message flow is no sequence flow | The second relation. Nothing else of BPMN |
| The words token and firing | Petri nets | The words alone. Here a firing consumes nothing, and what is ready is read from states, not from a count of tokens |
| The name | Ross Ashby's "kinematic graph", in *An Introduction to Cybernetics*, 1956 | The name alone |

## Why

**Why one state.** The engine that kinegraph replaces kept what admits an emission in one place, what makes a node ready in another, and a few facts that change both in its host. Each was right, and no text could say what "the state" was. One value can be saved, compared and replayed, and laws 2 and 11 can be stated at all.

**Why the record is what arrived.** A record of what was decided would have to be kept true to the rules that decided it, across editions. A record of what arrived needs only that the rules give the same answer twice, which law 1 holds.

**Why three states for an edge, and joins that wait.** A join that answers before its in-edges settle must guess whether more can still arrive. A graph with no cycle, in which every branch that is not taken says so, never has to guess: a join becomes a table. The cost is that no join answers early. Collect's deadline is the one place where the engine stops waiting, and §2.4 says what decides there.

**Why a stall is a failure in every region.** With these rules a quiet run with an unsettled firing cannot happen. If it does, a rule is broken, and a run that says so is worth more than one that ends as completed with the firing quietly skipped.

**Why a guard that cannot be evaluated fails.** Read as false, a mistake in a guard routes a run down the wrong branch and leaves no trace. A failure names the guard.

**Why no claim to be a Petri net.** A firing here removes no token, and readiness is read from the states of in-edges. The words token and firing are kept because they are the plain ones. The theory that fits is tagged-token dataflow over a log that only grows.

**Why laws with tests, and no proof.** At this size a proof covers an abstraction of the code, and a second specification drifts from it. A law that a generated test breaks is found in the code where the fault is.
