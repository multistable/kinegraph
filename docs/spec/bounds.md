# Bounds

What bounds a value, a file, a run and a request, and what has no bound.

Most bounds are stated on the page of what they bound, and §3 says where. This page states the ones that no other page owns: the size of a value, how deep what is read may nest, and the bounds of an expression. It also says what the Temporal runner adds (§5). No setting changes a bound of this page.

## 1. A value

**A value is at most 1,048,576 bytes,** counted in its canonical form ([document](document.md) §1), **and nests at most 128 deep** (§7).

**The bound holds wherever a value enters.** At each point of entry of the types page's table ([types](types.md) §2.5), a value that is larger or deeper does not pass, whatever its schema says, and what follows is what follows there of any value that does not pass. Its violation points at the whole value, and gives the bound as what was expected. The bound is of the value that enters. What the engine puts around one on a port is not counted: the `value` that holds what a transform works out ([kinds](kinds.md) §2), and `matched_at` beside a trigger's event ([document](document.md) §5). A failure is counted as the engine writes it ([errors](errors.md) §1).

A run's output is a value too. One that does not pass the bound cannot be worked out, and the run ends as `failed` ([machine](machine.md) §5.10).

**A call's body may be twice as long as a value** ([API](api.md) §1), so that a value at its bound reaches what validates it, whichever call carries it. A message whose payload is past the bound is refused as `malformed`, at `/payload`, as a deployment's evidence is ([deployments](deployments.md) §2), and its run is handed nothing of it. A worker that settles over HTTP with a result past the bound, in a body that is within the call's own, is told `violated`, as of any result that does not pass ([worker](worker.md) §3). A body that is longer is `too_large` (API §4), whatever it holds. A request at the door has a bound of its own ([starts](starts.md) §4.3).

**Nothing that is read nests deeper than 256,** which is twice what a value may: a value stands inside what carries it, and one at its bound must be read there to be judged as a value. The check refuses a document (document §7), a manifest or a lock file that nests deeper, and gives its findings of a scenario's file that does, with which rehearsals refuses the scenario as `file_refused` (scenario §6). A request's body that does is `malformed` (API §4).

**A run's state has no bound of its own.** It enters nowhere, so the bound of a value is not asked of it. It holds each token's payload (machine §7), so it grows with what the run takes in.

## 2. An expression

**An expression is at most 8,192 characters, and its tree is at most 64 deep,** counted from the whole expression, which is 1, down to its deepest operand (types §2.4). The depth is counted on the text as JSONata's grammar reads it, and on no program's tree of it: a literal, a name and a variable are each 1 deep, `$` and `$$` among the variables, and so is a path whose steps are each a name, a variable, `*`, `**` or `%`, however many it has. Whatever else is one deeper than its deepest operand, and 1 deep where it has none. Its operands are every expression that the grammar reads inside it: an operator's one side or two, a function's arguments and what names the function, a built object's keys and values, a built list's items, a condition's parts, the expressions of a block of more than one, a path's other steps, and what stands between the brackets of a path's step. Parentheses around one expression add nothing, and a chain of one operator is grouped as the grammar groups it: `a & b & c` from the left, so it is 3 deep, and `$a := $b := c` from the right. A binding with `@` or `#` adds nothing: a step that carries one is counted as the step alone, and one with `@` that stands on no step of a path binds nothing. A character is a Unicode code point. A predicate is at most 64 deep, counted in the same way through the predicates that it joins, and a predicate's pattern is at most 8,192 characters, and builds to at most 10,485,760 bytes, as the `regex` crate counts what it builds of a pattern. The check refuses what is past one of these (document §7).

**No limit of time is set on an expression,** and §4 says what that leaves open.

## 3. Where each bound is stated

| What is bounded | Stated by |
|---|---|
| a node's label, the attempts at its work and the wait between them, and the time of an attempt and of a held firing | document §2 |
| a space's name | [principals](principals.md) §1 |
| a workflow's name, and a name in a document | document §1, §2 |
| the name of a run's label | [starts](starts.md) §1 |
| an identity provider's prefix, how long its keys count and what one read of them may take, how far two clocks may differ, and how many identity providers a server trusts | principals §2.1 |
| a trigger's slug, how old a signed request may be, and a request's body at the door | starts §4.1, §4.2, §4.3 |
| a connection's name | [providers](providers.md) §3 |
| the cap of a port and of a receive, and how deep calls nest | [foundations](foundations.md) §2.6, [manifest](manifest.md) §3 |
| the items that a map takes, and how many are at work at one time | [kinds](kinds.md) §3 |
| how long a wait and an approval may last | kinds §4, §6 |
| how often a worker beats, when an attempt is lost, and how long a worker's request for jobs waits | worker §4, §5 |
| the id that a turn gives a job or an approval that it asks for | worker §3 |
| a message's id | API §7.1 |
| a request's body, a list's page, how long a request waits, how many requests a server holds open at one time, and the connections that it keeps beside them | API §1, §5, §6, settings §2 |
| what `http_request` reads of a reply, and what `llm` asks for | [pack](pack.md) §3, §6 |
| how many turns an agent asks its model in, the most that the model may give back in one reply, the length of its window, and a tool's name for the model | [agent](agent.md) §1, §8 |
| how many summaries of a firing's turns a record holds, and how long a record is kept | [record](record.md) §2.8, §5 |
| the store's connections, and how long one call to the database may take | [settings](settings.md) §2 |
| the occurrences of one execution of a program of Temporal's, and how long it lasts | [Temporal runner](temporal.md) §7 |
| the occurrences that a run goes on from between two snapshots, under the local runner | [local runner](local.md) §5 |
| the line that the command line prints, and a text of the caller's in it | [command line](cli.md) §10 |
| the most of a number in a published format, and the instants that the engine holds | types §2.6 |

## 4. What has no bound

- **How many nodes and edges a document holds.** The body of a deployment bounds a space's documents and manifests together (API §1).
- **A run's state, the time that a run lasts, and the events that one open firing takes in** (§1, foundations §2.6).
- **The runs of a space, and the jobs that are open at one time.** A map's `max_concurrent` bounds the jobs of that one map (kinds §3).
- **A run's labels:** how many a run has, and the length of each one's text short of a value's bound (§1). The body of a start bounds those that it carries (API §1).
- **The jobs and the approvals that one process asks for**, in all and at one time (machine §5.11).
- **What an agent uses of its model in all** (agent §6).
- **Requests in a span of time.** The engine counts none, and refuses none for how many came before it. What a server holds open at one time is bounded (API §6).
- **The time for which a stream is open.** A stream closes with its run or with its credential, and a credential that has no time closes none (API §6).
- **The work of one expression.** The length of its text bounds what it says and not what it builds: a few characters write a long list. An expression that builds more than a value may hold fails where its result enters (§1), and nothing stops it sooner.
- **A schema's pattern** (types §2.1). The bounds of §2 are a predicate's pattern's alone. Nothing bounds the length of a schema's pattern, and the check refuses one that the `regex` crate finds too large to build, at a size that no page states.

Whoever runs a server bounds its requests in front of it, where they need to. Whoever deploys a workflow answers for what its expressions, its maps and what its processes ask for cost the server.

## 5. Under the Temporal runner

Temporal has bounds of its own, which its own settings state, and kinegraph changes none of them. They bound what is handed over in one piece, what a program asks for at one time, what is open at one time, and what Temporal keeps of one execution of a program (Temporal runner §7).

**The runner cuts what only it could cut.** A snapshot grows with its run, and no author bounds it, so the runner hands it to the store in pieces (Temporal runner §7). What an author writes, the author bounds. This is what follows from each of Temporal's bounds:

| Temporal bounds | What follows |
|---|---|
| what is handed over in one piece: what an activity is given and what it gives back, a signal, an update | A value at its bound fits, as Temporal is shipped. What a job is given as a whole may not, since a turn is given its configuration, its state and an event together. Nor may what one step writes to the record (record §1), where the step made several large values |
| what a program asks for at one time | A step that starts several jobs, each with a large configuration, may go past it |
| the activities of one program that are open at one time | A map of thousands of items that states no `max_concurrent` may go past it |
| the updates of one program that are open at one time, and those of one execution | A message or an answer that Temporal refuses for their number is answered `unavailable`, and nothing was taken (Temporal runner §3) |
| the length and the size of what it keeps of one execution | An execution continues as new before it meets them (Temporal runner §7). A snapshot is read into what Temporal keeps of the next execution, so a run's state has to fit in one. A run whose state alone makes Temporal say that what it keeps is long continues as new after each occurrence that it takes, and Temporal ends the program of one whose state is past its limit |

**Where a step asks more than Temporal takes,** Temporal ends the program, or stops carrying it on. Where Temporal ends it, the runner's look writes the run as `terminated` (Temporal runner §8). Where it does not, the run stays `running`, Temporal shows what it refused, and someone ends the program with Temporal's own tools.

These are Temporal's bounds and not the engine's, and the local runner has none of them. One behaviour on every runner (L13) is said of runs that stay within them. A workflow whose values are small beside the bound of §1, and whose maps state `max_concurrent`, stays within them.

## 6. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| # | Law | Held by |
|---|---|---|
| B1 | **A value has one bound, wherever it enters.** At each point of entry and under each runner, a value of 1,048,576 bytes that nests 128 deep passes the bound, and a value one byte larger or one deeper does not, with the same violation | the bounds' suite, which gives both values to each point of entry, under the local runner and under the Temporal runner; so far, of the machine with no runner, `a_value_at_the_bound_is_within_it_and_one_past_it_is_not`, `a_start_whose_event_or_input_is_past_the_bound_is_refused`, `a_configuration_past_the_bound_fails_the_firing_with_config_violated`, `a_result_past_the_bound_fails_the_attempt_with_result_violated`, `a_failure_past_the_bound_fails_the_attempt_with_failure_violated`, `a_transform_s_value_past_the_bound_fails_its_firing_with_emission_violated`, `a_switch_s_emission_past_the_bound_fails_its_firing_with_emission_violated`, `an_emission_past_the_bound_closes_its_firing_on_failed_with_emission_violated`, `a_message_s_payload_is_held_to_the_bound_before_its_schema` and `an_output_past_the_bound_fails_the_run_with_no_output_at_the_output`, over the eight points of entry of [types](types.md) §2.5 that it carries out in this build, what the engine works out for a port being held at a transform, and at a switch by the value past the bound alone, and over the output (§1); and, of a message that no run is handed, `a_payload_past_a_value_s_bound_is_malformed_and_no_run_is_looked_up`, at the call, and `a_message_s_payload_past_a_value_s_bound_is_malformed_at_the_payload`, in a scenario |
| B2 | **What is past a bound is refused, and never tried.** The check refuses a name, an expression, a predicate and a predicate's pattern past its bound, and a file that nests deeper than 256, before any of them is evaluated or read into a graph | the check's cases, one planted at each bound and one past it; so far `a_workflow_s_name_is_refused_one_character_past_its_bound`, of a workflow's name, `a_name_in_a_document_is_refused_one_character_past_its_bound`, of a node's id, an edge's `from`, `port` and `to`, and a switch's case's `port` and its `default_port`, and `an_example_s_port_is_no_name_one_character_past_its_bound`, of an example's `port`, each at its bound and one past it; `an_expression_is_refused_one_character_past_its_bound` and `an_expression_is_refused_one_level_past_its_bound`, of an expression, and `a_predicate_is_refused_one_level_past_its_bound`, of a predicate, each in a document at its bound and one past it; `a_pattern_is_refused_past_its_bounds`, of a pattern's characters at their bound and one past it, and of what it builds within its bound and past it; and `a_file_nested_as_deep_as_the_bound_is_parsed` with `a_file_nested_one_level_past_the_bound_is_refused_where_that_level_opens`, of a file |

## 7. Words

These are the bounds page's own words, and no context's. Every other word of this page is the one that its context's page defines, or, for the program's own words, the page of the program that states it ([contexts](contexts.md) §3).

| Word | Meaning |
|---|---|
| **bound** | the most, or the least, that something may be |
| **nests**, of a value | a value that is no object and no list nests 0 deep. An object or a list nests one deeper than the deepest value that it holds, and 1 deep where it holds none |

A *cap* is the [foundations](foundations.md)' word for the bound of a port and of a receive.

## Why

**Why every value has one bound.** A bound for each way in would have to be learned once for each, and a value that passed one would be refused at the next. One bound is one number to know, and it is the bound that a collect already had.

**Why 1,048,576 bytes.** A value is what a step reads and writes whole, and what a record keeps whole (record §4). Something larger is a file, and a run carries a file by its address. The number is also one that every way in can carry: a call's body, and what Temporal hands over in one piece as it is shipped.

**Why no setting changes a value's bound.** A workflow that runs on one server would fail on another, and could not be moved between them.

**Why what is read may nest no deeper.** What reads a nested value goes as deep as the value does, and a program that goes too deep stops altogether. A stated bound refuses the file instead, and every reader agrees on what is too deep. It is twice a value's, as a body's length is, for the same reason: what carries a value is larger than the value.

**Why no limit of time on an expression.** A limit of time is a clock, and the machine reads none (L1). A step that was cut short when it ran would not be cut short when its run is read again, and the two would give different states (L2).

**Why the engine counts no requests.** A bound on requests in a span of time is a judgement about one server's load and its callers. Whoever runs the server can make it, and has the means in front of the server. A bound for each caller is a judgement about callers that do not trust each other, and a server of one team behind one sign-in needs none. The first server whose spaces belong to parties that do not trust each other is where one is first needed.

**Why the runner cuts the snapshot and nothing else.** A snapshot holds every token that its run took in, so a run that lasts would go past Temporal's bound on one piece by lasting, whatever its author wrote. Every other piece is as large as a value, a step or a map that an author wrote, and the author can make it smaller.
