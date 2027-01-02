# Types

What a value may be, where a workflow says so, and what the check proves before a run starts. This page builds on the [foundations](foundations.md) and uses their words. It has the same parts: the model in ten statements, the rules that the statements leave open, the laws, the words, and the reasons.

## 1. The model

**1. Checked is a type.** Reading a document gives a document. Only the check gives a checked graph, and the machine, the stores and a deployment take nothing else. The check cannot be forgotten, because nothing takes what the check did not make.

**2. There is one small language of types.** It says: any value, null, a boolean, an integer, a number, text, one of a fixed set of values, a list, an object, a type or null, a union that a tag tells apart, and a type used by name. A schema is written as JSON Schema, and its *types* are the part of it that the check reads.

**3. `unknown` belongs to one position.** Where a schema says nothing about a position, that position's type is `unknown`, and the positions beside it keep their types.

**4. Every read has a type, and so has every destination.** A *read* is one point where a document takes a value from elsewhere, and its *destination* is what the value feeds: a field of a node, a slot, a guard, a key of an object that an expression builds. The check proves that each read's type fits its destination, and refuses the document where it does not.

**5. An expression is parsed once.** The check parses every expression, in every form, into a tree that says what the expression reads and what it gives. An expression that does not parse refuses its document, and the evaluator takes the parsed tree alone.

**6. Each form of expression gives a stated type.** A path gives the type at the path, a template gives text, and a predicate gives a boolean. For any other expression the check works the type out from its tree, and where it cannot, the author states it.

**7. Types reach wherever a read is legal:** the run's input, what any earlier node emitted, a map's item, a collect's list, what a called workflow gives, a trigger's event, and the graph's own output.

**8. A declared schema is enforced wherever a value enters, save what it states of a secret's text, or it cannot be declared.** One validator validates a value against a schema. A value that does not pass is described in one way, and each point of entry has one consequence. What a schema states of a secret's text is enforced at no point of entry, since the engine does not see that text: the kind's type answers for it (§2.5).

**9. There is one model of a value.** Every form of expression and every runner carries the same values: what a number is, when two values are equal, and that no value changes its type by itself. What a form does with a missing operand is stated once for each form.

**10. Fit between workflows has a direction.** What a caller sends must fit what the callee takes, and what the callee gives must fit what the caller reads. The same rule says when a kind owes a new version.

## 2. The rules that the statements leave open

### 2.1 The language of types

| A type | Its values | Written as |
|---|---|---|
| `unknown` | any value | a schema that names no type |
| null | null | `"type": "null"` |
| boolean | true or false | `"type": "boolean"` |
| integer | a number with no fraction | `"type": "integer"` |
| number | any number. An integer is one | `"type": "number"` |
| text | a string of characters | `"type": "string"` |
| fixed values | one of the values that it lists | `enum`, or `const` for one |
| list | items of one type | `"type": "array"` with `items` |
| object | named keys, each with a type and each required or not; and what its other keys may be: nothing, anything, or values of one type | `"type": "object"` with `properties`, `required`, `additionalProperties` |
| a type or null | a value of the type, or null | `"type": ["string", "null"]`, or `anyOf` with null |
| tagged union | one of several objects, told apart by one key that each of them fixes to a value of its own | `oneOf` |
| named type | a type that is defined once and used by its name. A name may not lead back to itself | `$ref` into `$defs`, or into `definitions` in Draft 7 |

**A schema that a field of a document or of a manifest holds is a JSON object,** and `{}` names no type. Inside one, `true` and `false` stand where JSON Schema allows a schema, as in `"additionalProperties": false`.

An object that takes no other key is *exact*, and one that takes any is *loose*. A schema that says nothing of its other keys is loose, as JSON Schema has it.

A position is an object or a list only where `type` says so. `properties` and `items` say nothing of a value of another type, so without `type` beside them the position is `unknown`.

A schema names its draft, and one that names none is read as the 2020-12 draft of JSON Schema. The check reads Draft 7 too. Within the language the two drafts differ in one thing: Draft 7 ignores every keyword beside a `$ref`. The check follows it, and reads a Draft 7 schema as the 2020-12 schema that leaves those keywords out.

A schema that a field of a document or of a manifest holds is read on its own: each `$ref` in it resolves as JSON Schema resolves it in a file that holds that schema and nothing else, never against the file that holds it. So the `$defs` that it names travel with it, and a schema reads the same wherever it is held. The check refuses a `$ref` or a `$dynamicRef` that does not resolve inside that file as it is written, whether it names another file or a place that the file does not hold. What Draft 7 ignores beside a `$ref` can still be resolved into, as `definitions` are. The engine fetches no schema, at the check or in a run, so a run would have nothing to validate a value against there (§2.5).

**Some schemas the engine validates no value against, and the check refuses each (§2.5).** Beside one with a `$ref` or a `$dynamicRef` that does not resolve, they are: a schema whose `$schema` names anything but the 2020-12 draft or Draft 7; one that is no schema of its draft; one that states `$schema` or `$id` below its root, where a draft or a schema of its own would start; one whose root states an `$id` that is no URI reference; and one that holds a value to a pattern, a `pattern` or a key of `patternProperties`, which Rust's `regex` crate does not build: a pattern that is no regular expression as the crate reads one ([document](document.md) §4), or one too large for it. The check may leave unrefused a pattern that the schema holds no value to, such as one under `$defs` that no `$ref` names. The bounds of a predicate's pattern are not a schema's pattern's ([bounds](bounds.md) §2, §4).

A schema may say more than a type:

- A *refinement* narrows a type that the language can say and leaves it that type: a pattern or a length on text, a range on a number, a count on a list.
- Any other keyword that can refuse a value says what the language cannot: a union with no tag, `allOf`, `not`, `if`, a name that leads back to itself.
- A keyword that only describes refuses no value and is no part of a type: a title, a description, a default. So is `format`, which the engine never asserts.

Each keyword only narrows what a schema takes. So the check may leave a keyword out and still be right: it then reckons with more values than the schema takes, never with fewer. For a value that is read, that is safe as it stands. For a destination, the run closes the gap, because it validates the value against the whole schema as the value enters (§2.5); for a secret's text, which the engine does not see, the kind's type answers (§2.5). So the check reads the keywords of the language and leaves the rest to the run. A literal is the one value that the check has in hand, and it holds a literal to the whole schema at its position ([document](document.md) §4). A position with no keyword of the language is `unknown`.

Two keywords of the language speak of what a neighbour leaves over, and the check reads each only where that neighbour is absent:

- `additionalProperties` speaks of the keys that `properties` and `patternProperties` do not cover. Beside `patternProperties`, the object is read as loose.
- `items` speaks of the items that `prefixItems` does not cover, and in Draft 7 an `items` that is a list plays that part. Beside either, the items are `unknown`.

### 2.2 Reads

A document reads from these sources, and each has a type:

| What is read | Its type |
|---|---|
| The run's input | the input schema that the workflow declares, and `unknown` where it declares none |
| What an earlier node emitted, which is a reference | the payload schema of the port |
| How an earlier node's firing settled, and its error | fixed by the engine |
| Inside a map's region, the item | the type of the items of the list that the map is over |
| What a collect gathered | a list of what each item's work gave |
| What a called workflow gave: its emissions and its output | its interface (§2.7), as the deployment that carries the caller leaves the callee |
| A trigger's event | the schema that the trigger declares for it, and `unknown` where it declares none. For the trigger that takes a call, the workflow's input schema, since a call's arguments are the run's input |
| The time | text, an instant (§2.6) |
| The run and its space | fixed by the engine: the run is an exact object of four keys (document §4), and its space is text |
| A secret | text. The machine carries its name alone |

A read names a source and then a path of keys and indexes into it. A path inside a step of another, as in a filter, starts at the item that the step is at, and is a read within the source of that path. A read that names no source, as one of the whole of what its expression is given, is refused before any type is looked at (document §4, §7). Five rules give a read a type or refuse it.

1. **A reference names an ancestor.** A node reads what a node before it in the graph emitted, never itself and never a node after it. A node may be in more than one region (foundations §2.1). One that is in a region other than the root region is read only by a node that shares such a region with it: it fires once for each tag of each region that it is in, so a read of it by a node that shares none of them, or by the graph's output, names no one firing, and the check refuses it. A reader that is also in a region that the node is not in may fire under that region's tags too, where the node has no firing, and rule 5 says of the read whether it may be missing. What a collect gathered is the way out of its map's region.
2. **A key that need not be there reads as its type, and may be missing.** A read of a missing key gives no value, and nothing makes a null of it (§2.6). So a read of a key that its schema does not require has the key's type, and the check knows one thing more of it: it *may be missing*. So may a read of an item of a list, which may be shorter, and so may every read below such a key or item. An object that is given such a read at a key need not have the key, whether an expression builds the object or a document writes it. A key that is there and holds null is another matter: its schema says whether it may, as "T or null".
3. **A read names only what a schema declares.** The check decides each key by what it is read from:
   - an exact object, or a position that takes no object: the key cannot be there, and the read is a mistake. A step by key through a list is such a mistake in a slot and in a predicate; in an expression it maps over the list (§2.4). An index into a position that takes no list is such a mistake wherever it stands, though an expression would read it, as JSONata reads a single value as a list of one (document §4);
   - an object whose other keys have one type: the read has that type, and may be missing;
   - a loose object, or an `unknown` position: the key may be there, and so may an item at an index into the `unknown` position, and the check cannot tell the read from a mistake.

   The document is refused in the first case until the path is mended, and in the third until a type is stated where the value is made. A read may end at a declared position whose type is `unknown`.
4. **Several ports are taken in turn.** Where the reader can be reached from more than one port of the node that it reads, the check takes each of those ports in turn and checks the reader once for each. Every read of that node is then typed from the one port, and so is each expression that holds such a read, so no read needs a type that covers two ports. A key that one port declares and another cannot take is missing from the other. The read is a mistake only where none of them declares the key. A read into a tagged union takes each member in turn, in the same way. Under a tag that one of that node's ports made (foundations §2.1), a read of the node gives the token that made the tag, whichever other port also reaches the reader. Under any other tag, a read gives nothing of a port that makes tags. Of the other ports that reach the reader, more than one may hold a token of the firing that is read, since a node that stays open inside a region makes no tags there (foundations §2.1). A read then gives the token of the first of those ports that holds one, in the order of the document's edges: a port stands where the first edge that leaves it stands. Nothing is emitted on `error` (foundations §2.3), so it is no port to read from. Beside another port that reaches the reader, it makes the read one that may be missing; where it alone reaches the reader, as it does the guard of an edge that leaves it, a read of what the node emitted is a mistake. Such a reader reads the node's error, at `steps.<id>.error` (document §4). No edge leads to the graph's output: every port of a node that it reads reaches it, but a port that makes tags (foundations §2.1), of which the output reads nothing, so that a read which only such a port could give is a mistake. Its read gives the token that the node's firing holds under the root tag, whichever port holds it. Such a firing holds at most one token that makes no tag, which a node that settles once emitted or which closed a node that stays open; or, where a switch made several ports active, one on each, and those are equal ([kinds](kinds.md) §2). So no order of ports decides what the output reads.
5. **A read of a node that need not have fired may be missing.** A node fires when its join is satisfied, and only `all_success` needs every in-edge taken. So a read of an earlier node is *sure* where a path of edges leads from the port to the reader and every node on it after the node that is read joins by `all_success`, the reader among them: the reader then fires only where that port was active. Where such a path leads from `error`, the reader fires only where the node's firing failed: the path makes the node's error sure, and nothing that the node emitted. No path through a collect makes a read sure: a collect fires when its region's work has settled or it stops waiting, whatever its in-edges came to (foundations §2.1). Any other read of a node may be missing. What an edge or a message edge reads, in its guard or its payload, it reads where its port is active: it is sure of that port's node, and of an earlier node by the same rule, with the port's node as the reader. An edge on `error` reads where the firing failed: it is sure of the node's error, and of nothing that the node emitted. Every read of a node in the graph's output may be missing: the output is read when the run completes, whatever was skipped on the way.

A type is stated where a value is made: in the workflow's input schema, in the schema that a trigger declares for its event, and in a node's configuration, for a port whose kind leaves a position `unknown`. A kind that has such a position in a port says which field of the node's configuration states it. The engine validates the value against the stated schema when the value is made (§2.5).

### 2.3 Fit

A type *fits* another when every value of the first is a value of the second. The check asks it of every read whose destination expects a type, and the answer is yes or no.

- Every type fits `unknown`. `unknown` fits `unknown` and nothing else.
- A type fits itself, and an integer fits a number.
- Fixed values fit a type when every listed value is a value of it.
- A type fits "T or null" when it fits T, and null fits it. "S or null" fits "T or null" when S fits T, and fits no type that takes no null.
- A list fits a list when its items' type fits the other's.
- An object fits an object under the four conditions below.
- A tagged union fits a type when each of its members does. An object fits a tagged union when its tag is one fixed value and it fits the member with that tag.
- A named type fits as what it names does.

An object says what its other keys may be, the ones that it does not name: nothing, anything, or values of one type. "Anything" is `unknown`. An object fits an object when all four are true:

- each key that the second requires, the first requires too;
- each key that both name has, in the first, a type that fits its type in the second;
- each key that the first alone names has a type that fits what the second says of its other keys. Where the second says nothing may be there, it does not fit;
- what the first says of its other keys fits what the second says of its own, and fits the type of each key that the second alone names. Where the first says nothing may be there, this is true.

So a loose object never fits an exact one: it may carry a key that the exact one refuses. Where an object is refused for that alone, the finding says so and names `additionalProperties` as the mend.

Whether a read may be missing is no part of its type. It shows in the object that holds the read, where the key need not be there (§2.2), and a node's configuration is such an object. So the first of the four conditions answers for it. A destination that requires the key refuses the read: the finding names the key, and the key or the item that need not be there where the value is made. A destination that does not require the key takes the read where its type fits, and in a run where the read gives no value the key is left out (§2.6). Fit answers for what a schema requires of a key and for no more: a requirement that the language of types cannot say, as that one of two keys be there, is the run's to enforce, when the configuration is validated after its reads are resolved (§2.5).

Three values a document writes whole, with no object around them whose schema could let them go: the graph's `output`, a trigger's `input_mapping` and a message edge's `payload`. Nothing can leave such a value out, so it has to be there. The check refuses one whose tree may be missing, as it refuses a read at a key that its destination requires. In a run where one gives no value all the same, as where its type is `unknown`, it cannot be worked out, and the page that states it says what follows. What those pages say of the value left out, they say of a document that does not write it, and of nothing else.

A refinement is no part of fit. Where a destination has a refinement, the check answers for the type, and the run validates the value against the refinement as it enters (§2.5). Where a secret fills the position, the engine does not see the text, and the kind's type answers for the refinement where the work runs (§2.5). The check holds a literal to the refinement too, as to every keyword at its position (§2.1).

So `unknown` flows only into a destination that takes any value. A value that the check knows nothing about never reaches a field that expects a type: the author states its type first. A guard is the one exception, and it is validated when it runs (§2.4).

### 2.4 Expressions

A document writes a value in one of four forms:

| Form | Where it may stand | What it gives |
|---|---|---|
| A literal | anywhere | itself, as fixed values |
| An expression: text in JSONata | a field that its kind marks as taking one, and every guard | what its tree gives, by the rules below |
| A template: text with slots, each with a path | a text field that its kind marks as taking one | text. A slot takes any value, and §2.6 says how each prints |
| A predicate: a tree of comparisons over paths and literals | a guard | a boolean |

A path is written as JSONata writes one, with keys and with indexes into lists, and every form takes the same paths. A path alone is the simplest expression.

The check works out what an expression gives from its tree:

| The tree is | It gives |
|---|---|
| a path of keys and indexes from a source, or from the item of a step of such a path, where `$` alone is the item | the type at the path, by the rules of §2.2 |
| a path from a name that the expression binds | `unknown`, whatever the name was given |
| a path that steps through a list by a key | `unknown`. The step maps over the list, and gives one value where the list has one item, a list where it has more, and no value where it has none |
| a literal | fixed values |
| a test that two values are equal or differ, or `and` and `or` | a boolean |
| an ordering | a boolean. It may be missing where an operand may be |
| a test of membership, with `in` | a boolean |
| arithmetic | a number. It may be missing where an operand may be |
| a joining of text | text, whatever is joined |
| an object built key by key, with its keys written out | an exact object. Each key has the type of what it is given, and need not be there where that may be missing |
| a list built item by item | a list. Its items have the type that the written items share, where they share one. An item that is a path or another expression which may give a list is spread into the list, and the items are then `unknown` |
| a built-in function whose result has one type whatever it is given | that type. It may be missing where an argument may be. `$exists` and `$count` are never missing, since each gives a value where it is given none, and `$max`, `$min` and `$average` may be missing whatever they are given, since each gives no value of an empty list |
| anything else | `unknown` |

Where a row says that the result may be missing, the tree gives no value there, and §2.6 says what becomes of that where it is fed.

Arithmetic takes numbers, an ordering takes two numbers or two texts, a test of membership takes on its left a value that is neither a list nor an object, and a built-in function takes what each of its parameters says. The check refuses an operand or an argument of another type, `unknown` included: the author states the type where the value is made. An argument is checked against the parameter at the place where it is written, counted from the first, and the value that a `~>` gives is the first of those written. A function requires each parameter that its signature does not mark with `?`, the one that it marks with `-` among them. The exception is a call to a function whose signature marks its first parameter with `-`, which lets JSONata take the value that the call stands at as that argument: where such a call writes fewer arguments than its function requires, or where those that it writes do not fit the parameters counted from the first and do fit them counted from the second, the value that the call stands at is the first argument, and the written ones follow it. At the whole of what an expression is given, such a call is refused (document §4). A parameter that takes a list also takes one of the list's items alone, which the function reads as a list of one, so a parameter that takes a list of any value takes any value. A parameter that takes a list takes a path that steps through a list by a key too, where the same path would be taken with each list that it steps through read as one of its items. Such a path may be missing, since the step gives no value where the list has no item. Every other operand is a destination that takes any value, and so are a parameter that takes any value, a slot, and a key or an item of what an expression builds.

An expression can still fail when it runs, as where a function is given text that it cannot read as a number. It then fails the firing that it feeds, with `expression.failed` ([errors](errors.md) §3.1).

Where the answer is `unknown` and something reads into the result, rule 3 of §2.2 applies: the author states the result's type on the node that carries the expression, and the engine validates the result against it. A stated type promises a value: the position that it states is required, so a result that is not there does not pass. A transform states it in `value_schema` ([kinds](kinds.md) §2). Where the node that carries the expression has no field that states its type, as an effect has none, the author works the value out in a transform before that node, states `value_schema` there, and reads the transform's `value`. A trigger has no node before it, and its `input_mapping` reads `event` alone ([document](document.md) §5): what the mapping gives has to have a type that the check works out from the event's schema.

A guard is a destination that takes a boolean. The check refuses a guard whose tree gives another type, "a boolean or null" included, and a guard whose tree may be missing. Where the tree gives `unknown`, the guard is its own stated type, since a guard has nowhere else to state one: its result is validated as a boolean when it runs, and a guard that gives anything else, or no value, fails what it guards, as a guard that cannot be evaluated does: with `expression.failed`.

A predicate's operands have types too. An ordering takes two numbers or two texts, a test of text takes text, and a test of membership takes a list. A comparison whose operands can never have one type is false in every run, and the check refuses it and says so.

### 2.5 Where a value enters

A value *passes* a schema when every keyword of the schema is true of it, the refinements and the rest included. The engine validates a value against a schema at each point of entry, with one validator, and each point has one consequence:

| A value enters as | Validated against | Where it does not pass |
|---|---|---|
| A run's input | the workflow's input schema | The start is refused, and no run exists. A call that started it closes on its `failed` port |
| A trigger's event | the schema that the trigger declares | The delivery is refused, and starts nothing |
| A node's configuration, after its reads are resolved | the schema of its kind's configuration | The firing fails before any work is asked for, with `config.violated` |
| The configuration of a job that a process asked for | the schema of its kind's configuration | The job ends before any work is asked for, with `config.violated`, and its end is an event for the process's next turn ([machine](machine.md) §5.11) |
| The result of an attempt | the schema of the port that it names, for a turn the schema of each port that it emits on, and for a job that a process asked for the schema of its kind's `main`. What a turn gives on `failed` is held to the errors that its kind states ([errors](errors.md) §4) | The attempt fails with `result.violated`, and the node's rule for retries, or that of an asked job's kind, decides what follows, as for any failed attempt |
| The failure of a firing's attempt, or of an asked job's | what is stated for its error type: by the kind's manifest, or, for an error that a library or a provider makes, by its row ([errors](errors.md) §3.1, §4) | The attempt fails with `failure.violated` instead |
| What the engine itself works out for a port, as a transform's result | the schema of the port | The firing fails, with `emission.violated` |
| An emission that arrives as an occurrence of its own, from a mounted process or a called run | the schema of its port, and for what a mounted process closes on `failed` with, the errors that its kind states (errors §4) | The emission is refused, in its turn among the refusals of law 5. A closing emission that does not pass becomes a closing on the `failed` port, with `emission.violated` as its error |
| A message | the schema of the receive that it names | It gets the verdict that says so, and nothing else changes. One whose payload is past a value's bound is refused before the run is handed it (bounds §1) |
| A message of a process's own | the schema that the process's kind declares for it | It is refused, and the process takes no turn for it |
| The value that a person gives a question ([machine](machine.md) §5.6) | the question's `answer_schema` | The answer is refused with the violation, and the question stays open |
| The state that a process keeps between its turns | the schema that its kind declares for it | The turn fails as an attempt, with `result.violated` |

At each of these points a value is held to a value's bound as well, whatever its schema says, and one that is larger or deeper does not pass ([bounds](bounds.md) §1).

A value that does not pass a schema, a bound ([bounds](bounds.md) §1) or a rule of what a process may ask for ([machine](machine.md) §5.11), or what a kind's own types refuse of what the work is given ([worker](worker.md) §2), is described by one *violation*, the same at every point of entry: a pointer to the position in the value, what the schema, the bound, the rule or the type expected there, and the kind of value that was found ([errors](errors.md) §1). A violation never carries the value itself, and what carries the violation says the point of entry.

Every schema that a document or a manifest can state belongs to one row of this table, and so does the one schema that a turn gives, a question's `answer_schema`. There is no field for a schema that nothing enforces.

A worker is not among these points. The engine validates a configuration, a node's or that of a job that a process asked for, before its secrets are in, with each position that reads one counted as text (document §4). Where the work runs, the library puts the values in and reads the configuration into the type that the kind's code takes, and refuses what the type refuses, by no schema and with no validator ([worker](worker.md) §2). So what a kind's schema states of a secret's text is enforced at none of these points: the kind's type holds it, where its author has the type do so ([manifest](manifest.md) §5). What the type refuses fails the attempt with `given.violated`, and is described by a violation ([errors](errors.md) §1).

### 2.6 Values

A value is null, a boolean, a number, text, a list or an object. A run carries nothing else: a date and a decimal are not values of their own.

- **Missing is not null, and stays missing.** A key that is not there is *missing*, and a read of it gives no value. Nothing makes a null of no value. Where a document or an expression would hold the value, it is left out of what would hold it: a field of a node's configuration, as though the node had not written it, and a key of an object or an item of a list, whether an expression builds it or a document writes it. A slot prints it as empty text. A guard that is given no value fails what it guards (§2.4), and a value that a document writes whole cannot be worked out (§2.3). An operand is not held: the next point says what each form does with a missing one.
- **Each form says what it does with a missing operand.**
  - A predicate compares it as null, and has tests of its own for whether a key is there and whether it is null.
  - In an expression, a test that two values are equal is false where either is missing, and so are a test that they differ and a test of membership. An ordering and arithmetic give no value, and a joining of text takes it as empty text.
- **A number is one kind of value.** An integer is a number with no fraction: `1` and `1.0` are the same value, and the canonical form writes both as `1`. A whole number is exact up to 2^53. An identifier that may be larger is text. Every number in a published format, but a value, has a least and a most: a whole number held in 32 bits is at most 4,294,967,295, and every other number is at most 9,007,199,254,740,991, which is 2^53 − 1, the last whole number on which every reader of JSON agrees. A reader refuses a number past its most, as it refuses one of another form. Where a page states of such a number its least alone, as "0 or more" does, its most is the one of these two that its format's published schema states.
- **An instant is text**, in the form of RFC 3339 and in UTC. What the engine writes has one text for an instant: `YYYY-MM-DDTHH:MM:SSZ`, and where the instant has a fraction of a second, the fraction after the seconds as 1 to 9 digits, the last of them not `0`. Its seconds are `00` to `59`. The time that a run reads is one. An instant that the engine did not write, such as a scenario's `at`, may be written in two more ways, or in both at once: with a fraction of 1 to 9 digits that ends in `0`, and with `+00:00` where `Z` stands. No other text is an instant: not one with another offset, with a `t` or a `z` in lower case, with more than 9 digits of a fraction, or with a second of `60`. The engine holds an instant to the nanosecond, from the first of the year 0 to the last of the year 9999. Where it adds seconds to one, it takes them to the nearest nanosecond, and to the even one of two that are equally near; an instant that would be past the last is the last.
- **No value changes its type by itself.** A boolean is not a number and text is not a number: `true` does not equal `1`, and `"1"` does not equal `1`. A field that expects a number is not fed text that looks like one. An expression that wants another type says so, with a function or with an operator that is defined to give one, as a joining gives text.
- **A slot prints a value in one way.** Text prints as it is, null as empty text, a number and a boolean as JSON writes them, and a list or an object as JSON in its canonical form.

What a value is does not depend on the form of expression that reads it, or on the runner that carries the run.

### 2.7 Workflows and kinds

A workflow's *interface* is worked out from its checked graph: its input's schema, each emission that a caller may read with its schema, each receive with its schema, and the type of its output.

A caller fits a callee when both directions are right. What the caller sends fits what the callee takes: its arguments fit the input, and each message along a message edge fits its receive. What the callee gives fits what the caller reads: each read of an emission or of the output is typed by the callee's interface, by the rules of §2.2.

A deployment checks the workflows of one space together, each caller against each callee as that deployment would leave it, and a refusal names both. A call still chooses its callee when it fires, so its arguments are validated against the callee's input schema again there, as at any start (§2.5).

A *kind* is a named sort of node, with a version. Its *manifest* states what a node of the kind is configured with and what each of its ports gives, as schemas. A version is a promise, and the same rule of fit says when it is kept. Within one version:

- what a kind takes may only grow: the old configuration's type fits the new one, and so does the type of each message that a process takes;
- what it gives must still fit what it promised: each port's new type fits its old one;
- a process still reads what it saved: the old state's type fits the new one.

A change that breaks one of the three owes a new version.

## 3. The engine's own formats

The rules for the engine's code are those of the repository's [coding style](../../.agents/skills/coding-style/SKILL.md). Four promises about the engine's own formats are ones that a client sees:

- **One model, in three languages.** The types that cross a boundary are defined once, in the engine. The schemas, and the TypeScript and Python types, are generated from them, and no client writes the model a second time.
- **A published format carries a version:** a document, a manifest, a lock file, a scenario, a snapshot and each call of a worker among them. The [versions](versions.md) page lists each that does, and the two that carry none (§1).
- **The errors that the engine makes are one whole list** ([errors](errors.md) §3), generated for every client.
- **The check reports every finding**, in a fixed order. A finding holds `at`, a JSON Pointer (RFC 6901) into the document, the manifest, the lock file or the scenario ([scenario](scenario.md) §6) that it is of; `file`, `line` and `column`, each counted from 1, a column in code points, where the check read a file; `rule`, the name of what the check found, one of a list that is generated for every client, each rule with what it means, how it is mended and an example; and `message`, which says in one sentence what is wrong, and the mend where a page states one (§2.3, document §4). A line ends at a line feed, at a carriage return and the line feed after it, or at a carriage return alone. The rules of a finding may grow, as a refusal's reasons do ([command line](cli.md) §3): a reader that meets a finding's rule that it does not know still has the finding's `at` and its `message`. Findings come file by file, in the order of the files' paths as text, and in one file by line, then by column, then by `message` as text. A finding of a deployment has no file, line or column, since a deployment gives its documents and its manifests in a request ([deployments](deployments.md) §2). In one manifest or document they come as the places that they point at are written in it, and then by `message` as text. In which order its manifests and its documents come, the deployments page says (§8). Only the machine's refusals stop at the first.

## 4. Laws

The [foundations](foundations.md) state the laws of a run. Two of them are this page's to explain: a payload passes its schema (L6), and fit follows direction (L18). The laws below are this page's own, and each names what holds it as foundations §4 says a cell does.

| | Law | Held by |
|---|---|---|
| T1 | **Checked or nothing.** Every checked graph was made by the check. The machine, the stores and a deployment have no way to take a graph that it did not make | the types; so far the graph's type, which has no public constructor, and `a_document_with_a_finding_gives_no_graph_though_every_field_was_read` |
| T2 | **Nothing is `unknown` in silence.** In a checked graph every read names only what a schema declares. A value of type `unknown` reaches only a destination that takes any value, or a guard, whose result is validated when it runs | a suite of properties over generated documents |
| T3 | **One violation, one consequence.** A value that does not pass a schema gives the same violation at every point of entry, and each point does the one thing that §2.5 says | the types, and a test for each point; so far `a_start_whose_event_does_not_pass_its_trigger_s_event_schema_is_refused_at_event`, of a trigger's event, `a_start_whose_input_cannot_be_worked_out_or_does_not_pass_is_refused_at_input`, of a run's input, `an_effect_whose_configuration_cannot_be_worked_out_or_does_not_pass_fails_before_any_attempt`, of a node's configuration, and `a_settlement_that_does_not_pass_is_the_failure_that_the_engine_makes_of_it`, of an attempt's result and of its failure |
| T4 | **A schema means the same in either draft.** A schema written to Draft 7, and the 2020-12 schema that the check reads it as, give the same types, and the same values pass both | a suite of properties; so far, of the values alone, `a_schema_written_to_either_draft_takes_the_same_values`, over four pairs of schemas that say the same in the two drafts, each read by the validator; of the types, none yet |
| T5 | **Values are equal in one way.** Every form of expression gives the same answer on whether two values that are there are equal, and no form changes a value's type to compare it | a suite of properties over generated values; so far `values_made_equal_are_equal_by_every_test_that_compares`, `values_made_equal_are_equal_by_both_operators` and `a_test_of_membership_compares_by_the_one_equality`, over a predicate's tests and an expression's operators of equality and of membership; over values that differ at one position, `a_value_changed_at_one_position_is_equal_by_no_test` and `a_value_changed_at_one_position_is_unequal_by_both_operators`; and over pairs of two types that read the same, `no_value_changes_its_type_to_be_compared` and `no_value_changes_its_type_for_either_operator` |
| T6 | **Missing stays missing.** A read that gives no value leaves nothing where its value would be held: no null, no key and no item. What would hold it is left out, a slot prints empty text, a guard fails what it guards, and a value that a document writes whole cannot be worked out. What a form does with a missing operand is the form's own rule (§2.6) | a suite of properties over generated documents and inputs; so far, of what a mechanism gives, `a_missing_value_is_none_and_a_null_is_null`, `what_is_missing_inside_a_value_is_left_out` and `a_built_object_or_list_leaves_out_what_is_missing`; and of what a slot prints in a run, `a_slot_prints_what_is_missing_as_empty_text` |

## 5. Words

These add to the words of the foundations. The page that owns a word says more about it, and never something else.

| Word | Meaning |
|---|---|
| **read** | one point where a document takes a value from elsewhere. A reference is a read of what an earlier node emitted |
| **destination** | what a read feeds: a field of a node, a slot, a guard, a key of a built object |
| **path** | the keys and indexes that a read names, in order |
| **position** | one point inside a value or a schema, which a path reaches |
| **`unknown`** | the type of a position that its schema says nothing about |
| **exact**, **loose** | of an object: it takes no key that it does not name, or it takes any |
| **missing** | of a key: not there, which is not the same as being null |
| **may be missing** | of a read, or of what an expression gives: there are runs in which it gives no value |
| **sure** | of a read of an earlier node: the reader fires only where that node's port was active, or, of a read of its error, only where its firing failed |
| **refinement** | what a schema says that narrows a type and leaves it that type |
| **stated type** | a schema that an author gives for a position that would be `unknown` |
| **expression** | text in JSONata, which reads values and gives one |
| **template** | text with slots, each of which prints the value at a path |
| **predicate** | a tree of comparisons that gives a boolean |
| **validate** | to try a value against a schema, in a run. Before a run, the check is of a document |
| **pass** | a value passes a schema when every keyword of the schema is true of it |
| **point of entry** | one of the points of §2.5, where a value is validated |
| **violation** | the one description of a value that does not pass a schema, a bound or a rule of what a process may ask for, or of what a kind's types refuse of what the work is given (§2.5) |
| **interface** | what a workflow takes and gives, worked out from its checked graph |
| **kind** | a named sort of node, with a version |
| **manifest** | what a kind states of itself: its configuration and its ports, as schemas |
| **rule**, of a finding | the name of what the check found, one of a list that is generated for every client, to which a later release may add |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| dynamic, untyped | `unknown` |
| coerce, cast | convert, which the engine never does by itself |
| compatible | fit |
| subtype | fit |
| closed and open, of an object | exact and loose. A firing closes, and a node stays open |

## Why

**Why checked is a type.** A check that has to be remembered is skipped where it is forgotten. A type cannot be forgotten: there is no other way to get the value.

**Why a small language.** Whether one full JSON Schema fits inside another cannot be decided in general, and where it can it is costly. A small language can be decided, by a list that fits on this page. What it cannot say is not lost: the run enforces it.

**Why the check may leave a keyword out.** A keyword only narrows, so what the check proves from some keywords stays true when the others are added. That is what lets one position be `unknown` without its port being so, and a refinement stand beside a type without hiding it.

**Why missing stays missing.** Null is a value, and a schema says where it may stand. An engine that wrote null wherever a read found nothing would put a value where the schema's author allowed none: every field that need not be there would have to take null as well, or every read of one would have to be guarded. And a field that holds null is not a field left out. A kind says what a field left out means, and that is what a node gets which does not write the field, so it is what a node gets whose read found nothing. Where a value must be there, the check says so before a run: it refuses a read that may be missing at a key that its destination requires, and in a guard. A node that need not have fired is the same case: a join that does not need every in-edge lets its node fire beside a branch that was skipped, and a read of that branch gives no value.

**Why a read names only what is declared.** A read of a key that no schema declares cannot be told from a typing mistake, and such a mistake gives no value in every run and says nothing. The price is a stated type where a value enters from outside, and where an expression's result cannot be worked out and is read.

**Why a read of several emissions goes by the document's order.** Two emissions of one firing on two ports contend for nothing unless one of them closes the firing (foundations §2.4). So they are independent, and a run is the same whichever was recorded first (law 7). A read that gave the one that came last would break that. The order of the document's edges is the same in every run, and a collect with several in-edges reads by it too (kinds §3).

**Why the graph's output reads whichever port holds the token.** No edge leads to the output, so no edge names a port for it, and it is read once, when the run completes. Under the root tag a firing then holds at most one token that makes no tag, or a switch's equal ones, so a port named in the read would choose nothing.

**Why a loose object never fits an exact one.** The run would refuse the first key that the exact one does not name, as the value enters. The check says so before the run.

**Why the type of an expression is worked out, and stated where it cannot be.** The rules of §2.4 are few on purpose. A checker that understood the whole expression language would be a second implementation of it, and the two would drift. Where the rules stop, the author's statement is short, and the run validates the value against it.

**Why an expression's test of membership takes neither a list nor an object on its left.** JSONata's own implementation looks for the value on the left among the items on the right. It finds null, a number, a text or a boolean where an item is equal to it, and a list or an object only where an item is the very one. Whether two reads of one path give the very one follows from how a library holds its values, so the library that reads an expression here may answer otherwise than JSONata's own. The check refuses the test whose answer this page could not state.

**Why a parameter that takes a list takes a path through a list.** A step through a list is `unknown` because it gives one value, a list or none, by how many items the list has. A function that takes a list reads the one value as a list of one and the list as it is, and where the step gives none its argument is missing, which the function's row answers (§2.4). So what makes the step `unknown` never reaches the function. Were the argument refused, the sum of a list's prices could not be written.

**Why `unknown` fits nothing but a destination that takes any value.** Any softer answer needs a third outcome, "cannot say", and a document full of those is a document that the check has not checked.

**Why a refinement is no part of fit.** Whether text matches a pattern depends on the value, which exists only in a run. The check answers what it can prove, and the point of entry answers for the rest, or for a secret's text the kind's type (§2.5).

**Why one validator and one violation.** A fault that is described in another way at each point where it can arise has to be learned once for each point. One description lets an agent mend the fault from the message alone, wherever it arose.

**Why each form keeps its own rule for a missing operand.** An expression is JSONata, and JSONata says what its operators do with a missing operand. A predicate compares one as null. Making one follow another would change what documents written in it mean, so the page states each, once.

**Why no value changes its type by itself.** A conversion that helps in one field hides a mistake in another: a boolean that equals 1, text that orders as a number. An author who wants a conversion writes it.

**Why fit has a direction.** A callee that takes more is safe for its callers, and one that gives more is safe for its readers. The other way round breaks them. The same two sentences decide a deployment and the version of a kind, so there is one rule to learn.
