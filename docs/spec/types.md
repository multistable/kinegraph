# Types

What a value may be, where a workflow says so, and what the check proves before a run starts. This page builds on the [foundations](foundations.md) and uses their words. It has the same parts: the model in ten statements, the rules that the statements leave open, the laws, the words, and the reasons.

## 1. The model

**1. Checked is a type.** Reading a document gives a document. Only the check gives a checked graph, and the machine, the stores and a deployment take nothing else. No door can forget the check, because no door takes what the check did not make.

**2. There is one small language of types.** It says: any value, null, a boolean, an integer, a number, text, one of a fixed set of values, a list, an object, a type or null, a union that a tag tells apart, and a type used by name. A schema is written as JSON Schema, and its *types* are the part of it that the check reads.

**3. `unknown` belongs to one position.** Where a schema says nothing about a position, that position's type is `unknown`, and the positions beside it keep their types.

**4. Every read has a type, and so has every place that a value goes.** A *read* is one place where a document takes a value from elsewhere. The check proves that each read's type fits the place that it feeds, and refuses the document where it does not.

**5. An expression is parsed once.** The check parses every expression, in every form, into a tree that says what the expression reads and what it gives. An expression that does not parse refuses its document, and the evaluator takes the parsed tree alone.

**6. Each form of expression gives a stated type.** A path gives the type at the path, a template gives text, and a predicate gives a boolean. For any other expression the check works the type out from its tree, and where it cannot, the author states it.

**7. Types reach wherever a read is legal:** the run's input, what any earlier node emitted, a map's item, a collect's list, what a called workflow gives, a trigger's event, and the graph's own output.

**8. A declared schema is enforced wherever a value enters, or it cannot be declared.** One validator holds a value to a schema. A value that does not pass is described in one way, and each place of entry has one consequence.

**9. There is one model of a value.** Every form of expression and every runner holds a value in the same way: what is missing, what is null, what a number is, and how a value prints.

**10. Fit between workflows has a direction.** What a caller sends must fit what the callee takes, and what the callee gives must fit what the caller reads. The same rule says when a kind owes a new version.

## 2. The rules that the statements leave open

### 2.1 The language of types

| A type | Holds | Written as |
|---|---|---|
| `unknown` | any value | a schema that names no type |
| null | null | `"type": "null"` |
| boolean | true or false | `"type": "boolean"` |
| integer | a number with no fraction | `"type": "integer"` |
| number | any number. An integer is one | `"type": "number"` |
| text | a string of characters | `"type": "string"` |
| fixed values | one of the values that it lists | `enum`, or `const` for one |
| list | items of one type | `"type": "array"` with `items` |
| object | named keys, each with a type and each required or not; and what else may be there: nothing, anything, or values of one type | `properties`, `required`, `additionalProperties` |
| a type or null | a value of the type, or null | `"type": ["string", "null"]`, or `anyOf` with null |
| tagged union | one of several objects, told apart by one key that each of them fixes to a value of its own | `oneOf` |
| named type | a type that is defined once and used by its name. A name may not lead back to itself | `$ref` into `$defs`, or into `definitions` in Draft 7 |

An object that takes nothing else is *closed*, and one that takes anything else is *open*.

A schema names its draft, and one that names none is read as the 2020-12 draft of JSON Schema, which is also a schema's canonical form. The check reads Draft 7 too. Within the language the two drafts differ in one thing, which the check follows: Draft 7 ignores every keyword beside a `$ref`.

A schema may say more than a type. A *refinement* narrows a type that the language can say and leaves it that type: a pattern or a length on text, a range on a number, a count on a list. Any other keyword that can hold a value out says what the language cannot: a union with no tag, `allOf`, `not`, `if`, a name that leads back to itself. A keyword that only describes holds no value out and is no part of a type: a title, a description, a default, a format.

The keywords of a schema all hold together. So the check reads the keywords of the language and is right about them, whatever stands beside them, and it leaves the rest to the run: each is enforced where a value enters (§2.5). A position with no keyword of the language is `unknown`. The check names every keyword that it leaves to the run.

### 2.2 Reads

A document reads from these places, and each has a type:

| What is read | Its type |
|---|---|
| The run's input | the input schema that the workflow declares, and `unknown` where it declares none |
| What an earlier node emitted, which is a reference | the payload schema of the port |
| How an earlier node's firing settled, and its error | fixed by the engine |
| Inside a map's region, the item | the type of the items of the list that the map is over |
| What a collect gathered | a list of what each item's work gave |
| What a called workflow gave: its emissions and its output | its interface (§2.7), as the deployment that holds the caller leaves the callee |
| A trigger's event | the schema that the trigger declares for it, and `unknown` where it declares none |
| The time | text, an instant (§2.6) |
| The run and its space | fixed by the engine |
| A secret | text. The machine holds its name alone |

A read names a place and then a path of keys and items into it. Four rules give it a type or refuse it.

1. **A reference names an ancestor.** A node reads what a node before it in the graph emitted, never itself and never a node after it.
2. **A key that need not be there reads as its type or null.** A read of a missing key gives no value, and the field that it feeds takes null (§2.6). So a read of a key that its schema does not require has the type "T or null", and so has a read of an item of a list, which may be shorter. In an object that an expression builds, such a key need not be there.
3. **A read names only what a schema declares.** A key that cannot be there, because the object is closed or the position holds no object, makes the read a mistake. A key that an open object does not declare, and anything inside an `unknown` position, may be there, and the check cannot tell such a read from a mistake. The document is refused in both cases: in the first until the path is mended, in the second until a type is stated where the value is made. A read may end at a declared position whose type is `unknown`.
4. **Several ports are taken in turn.** Where the reader can be reached from more than one port of the node that it reads, the check takes each of those ports in turn, and the read must fit its place from each. A key that one of them declares and another cannot hold gives null from the other. The read is a mistake only where none of them declares the key.

A type is stated where a value is made: in the workflow's input schema, in the schema that a trigger declares for its event, and in a node's configuration, for a port whose kind leaves a position open. A kind that has an `unknown` position in a port says which field of the node's configuration states it. The engine holds the value to the stated schema when the value is made (§2.5).

### 2.3 Fit

A type *fits* another when every value of the first is a value of the second. The check asks it of every read that feeds a place with an expected type, and the answer is yes or no.

- Every type fits `unknown`. `unknown` fits `unknown` and nothing else.
- A type fits itself, and an integer fits a number.
- Fixed values fit a type when every listed value is a value of it.
- A type fits "T or null" when it fits T, and null fits it. "S or null" fits "T or null" when S fits T, and fits no type that takes no null.
- A list fits a list when its items' type fits the other's.
- An object fits an object under the four conditions below.
- A tagged union fits a type when each of its members does. An object fits a tagged union when it fits the member that has its tag.
- A named type fits as what it names does.

An object says what its other keys may be, the ones that it does not name: nothing, anything, or values of one type. "Anything" is `unknown`. An object fits an object when all four hold:

- each key that the second requires, the first requires too;
- each key that both name has, in the first, a type that fits its type in the second;
- each key that the first alone names has a type that fits what the second says of its other keys. Where the second says nothing may be there, it does not fit;
- what the first says of its other keys fits what the second says of its own, and fits the type of each key that the second alone names. Where the first says nothing may be there, this holds.

A refinement is no part of fit. Where the place that a value goes holds a refinement, the check answers for the type, and the run holds the value to the refinement when it enters (§2.5).

So `unknown` flows only into a place that takes any value. A value that the check knows nothing about never reaches a field that expects a type: the author states its type first.

### 2.4 Expressions

A document writes a value in one of four forms:

| Form | Where it may stand | What it gives |
|---|---|---|
| A literal | anywhere | itself, as fixed values |
| An expression: text in JSONata | a field that its kind marks as taking one, and every guard | what its tree gives, by the rules below |
| A template: text with slots, each holding a path | a text field that its kind marks as taking one | text. A slot takes any value, and §2.6 says how each prints |
| A predicate: a tree of comparisons over paths and literals | a guard | a boolean |

A path alone is the simplest expression. There is one grammar for paths, and every form uses it.

The check works out what an expression gives from its tree:

| The tree is | It gives |
|---|---|
| a path | the type at the path, by the rules of §2.2 |
| a literal | fixed values |
| a test of equality, or `and`, `or` and `not` | a boolean |
| an ordering | a boolean, or null where an operand may be missing |
| arithmetic | a number, or null where an operand may be missing |
| a joining of text | text, whatever is joined |
| an object built key by key | a closed object. Each key has the type of what it is given, and need not be there where that may be missing |
| a list built item by item | a list of the items' type where they share one, and of `unknown` otherwise |
| a built-in function whose result has one type whatever it is given | that type |
| anything else | `unknown` |

Where the answer is `unknown` and something reads into the result, rule 3 of §2.2 applies: the author states the result's type on the node that holds the expression, and the engine holds the result to it.

A guard must give a boolean. The check refuses a guard whose tree gives another type, "a boolean or null" included. A guard whose type the check cannot work out is held to a boolean when it runs, and one that gives anything else fails what it guards, as a guard that cannot be evaluated does.

A predicate's operands have types too. An ordering takes two numbers or two texts, a test of text takes text, and a test of membership takes a list. A comparison whose operands can never have one type is false in every run, and the check refuses it and says so.

### 2.5 Where a value enters

A value *passes* a schema when the schema's every keyword holds of it, the refinements and the rest included. The engine holds a value to a schema at each place where one enters, with one validator, and each place has one consequence:

| A value enters as | It is held to | Where it does not pass |
|---|---|---|
| A run's input | the workflow's input schema | The start is refused, and no run exists. A call that started it closes on its `failed` port |
| A trigger's event | the schema that the trigger declares | The delivery is refused, and starts nothing |
| A node's configuration, after its reads are resolved | the schema of its kind's configuration | The firing fails before any work is asked for |
| The result of an attempt | the schema of the port that it names | The attempt fails, and the node's rule for retries decides what follows, as for any failed attempt |
| What the engine itself works out for a port, as a transform's result | the schema of the port | The firing fails |
| An emission of a firing that stays open | the schema of its port | The emission is refused and its emitter is told. A closing emission that does not pass fails the firing, with the violation as its error |
| A message | the schema of the receive that it names | It gets the verdict that says so, and nothing else changes |
| The state that a process keeps between its turns | the schema that its kind declares for it | The turn fails as an attempt |

A value that does not pass is described by one *violation*, the same at every place: the place, a pointer to the position in the value, what the schema expected there, and the kind of value that was found. A violation never holds the value itself.

Every schema that a document or a manifest can state belongs to one row of this table. There is no field for a schema that nothing enforces.

### 2.6 Values

A value is null, a boolean, a number, text, a list or an object. A run holds nothing else: a date and a decimal are not values of their own.

- **Missing is not null.** A key that is not there is *missing*, and a read of it gives no value. What is fed no value takes null: a field, a guard, the whole result of an expression. A template's slot prints it as empty text, and an object or a list that an expression builds leaves it out. A predicate can ask whether a key is there, and tells a missing key from one that holds null.
- **A number is one kind of value.** An integer is a number with no fraction: `1` and `1.0` are the same value, and the canonical form writes both as `1`. A whole number is exact up to 2^53. An identifier that may be larger is text.
- **An instant is text**, in the form of RFC 3339 and in UTC. The time that a run reads is one.
- **No value changes its type by itself.** A boolean is not a number and text is not a number: `true` does not equal `1`, and `"1"` does not equal `1`. A field that expects a number is not fed text that looks like one. An expression that wants another type says so, with a function or with an operator that is defined to give one, as a joining gives text.
- **A slot prints a value in one way.** Text prints as it is, null as empty text, a number and a boolean as JSON writes them, and a list or an object as JSON in its canonical form.

What a document that the check accepts means when it runs does not depend on which form of expression reads a value, or on which runner carries the run.

### 2.7 Workflows and kinds

A workflow's *interface* is worked out from its checked graph: its input's schema, each emission that a caller may read with its schema, each receive with its schema, and the type of its output.

A caller fits a callee when both directions hold. What the caller sends fits what the callee takes: its arguments fit the input, and each message along a message edge fits its receive. What the callee gives fits what the caller reads: each read of an emission or of the output is typed by the callee's interface, by the rules of §2.2.

A deployment checks the workflows of one space together, each caller against each callee as that deployment would leave it, and a refusal names both. A call still chooses its callee when it fires, so its arguments are held to the callee's input schema again there, as at any start (§2.5).

A *kind* is a named sort of node, with a version. Its *manifest* states what a node of the kind is configured with and what each of its ports holds, as schemas. A version is a promise, and the same rule of fit says when it is kept. Within one version:

- what a kind takes may only grow: the old configuration's type fits the new one, and so does the type of each message that a process takes;
- what it gives must still fit what it promised: each port's new type fits its old one;
- a process still reads what it saved: the old state's type fits the new one.

A change that breaks one of the three owes a new version.

## 3. The engine's own formats

The rules for the engine's code are those of the repository's [coding style](../../.agents/skills/coding-style/SKILL.md). Four promises about the engine's own formats are ones that a client sees:

- **One model, in three languages.** The types that cross a boundary are defined once, in the engine. The schemas, and the TypeScript and Python types, are generated from them, and no client writes the model a second time.
- **Every published format carries a version:** a document, a manifest, a snapshot, and each message between the engine and a worker.
- **Error codes are one closed list**, generated for every client.
- **The check reports every finding**, in a fixed order, each with its file, line, column and a pointer into the document. Only the machine's refusals stop at the first.

## 4. Laws

The foundations state the laws of a run. Two of them are this page's to explain: a payload passes its schema (L6), and fit follows direction (L18). The laws below are this page's own. None has its holder yet, and the change that builds a holder names it in this table.

| | Law | Its holder, to come |
|---|---|---|
| T1 | **Checked or nothing.** Every checked graph was made by the check. The machine, the stores and a deployment have no way to take a graph that it did not make | the types |
| T2 | **Nothing is `unknown` in silence.** In a checked graph every read names only what a schema declares, and a read whose type is `unknown` feeds a place that takes any value | a suite of properties over generated documents |
| T3 | **One violation, one consequence.** A value that does not pass a schema gives the same violation at every place of entry, and each place does the one thing that §2.5 says | the types, and a test for each place |
| T4 | **A schema reads the same in both drafts.** Within the language, a schema written to Draft 7 and its canonical form give the same types | a suite of properties |
| T5 | **A value means one thing.** Every form of expression gives the same answer about the same value: whether it is missing, whether it is null, and whether it equals another | a suite of properties over generated values |

## 5. Words

These add to the words of the foundations. The page that owns a word says more about it, and never something else.

| Word | Meaning |
|---|---|
| **read** | one place where a document takes a value from elsewhere. A reference is a read of what an earlier node emitted |
| **path** | the keys and items that a read names, in order |
| **position** | one place inside a value or a schema, which a path reaches |
| **`unknown`** | the type of a position that its schema says nothing about |
| **closed**, **open** | of an object: it takes no key that it does not name, or it takes any |
| **missing** | of a key: not there, which is not the same as holding null |
| **refinement** | what a schema says that narrows a type and leaves it that type |
| **stated type** | a schema that an author gives for a position that would be `unknown` |
| **expression** | text in JSONata, which reads values and gives one |
| **template** | text with slots, each of which prints the value at a path |
| **predicate** | a tree of comparisons that gives a boolean |
| **pass** | a value passes a schema when every keyword of the schema holds of it |
| **violation** | the one description of a value that does not pass |
| **interface** | what a workflow takes and gives, worked out from its checked graph |
| **kind** | a named sort of node, with a version |
| **manifest** | what a kind states of itself: its configuration and its ports, as schemas |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| dynamic, untyped | `unknown` |
| coerce, cast | convert, which the engine never does by itself |
| compatible | fit |
| subtype | fit |

## Why

**Why checked is a type.** A check that each door must remember to call is skipped by the door that forgets. A type cannot be forgotten: there is no other way to get the value.

**Why a small language.** Whether one full JSON Schema fits inside another cannot be decided in general, and where it can it is costly. A small language can be decided, by a table that fits on this page. What it cannot say is not lost: the run enforces it.

**Why the check may ignore what it does not read.** A schema's keywords hold together, so what the check proves from some of them stays true when the others are added. That is what lets one position be `unknown` without its port being so, and a refinement stand beside a type without hiding it.

**Why a key that need not be there reads as "T or null".** That is what the run does: a missing key reads as null. A check that called the read T would pass a document that fails on the first input without the key.

**Why a read names only what is declared.** A read of a key that no schema declares cannot be told from a typing mistake, and such a mistake gives null in every run and says nothing. The price is a stated type where a value enters from outside, and where an expression's result cannot be worked out and is read.

**Why the type of an expression is worked out, and stated where it cannot be.** The rules of §2.4 are few on purpose. A checker that understood the whole expression language would be a second implementation of it, and the two would drift. Where the rules stop, the author's statement is short, and the run holds the value to it.

**Why `unknown` fits nothing but a place that takes any value.** Any softer answer needs a third verdict, "cannot say", and a document full of those is a document that the check has not checked.

**Why a refinement is no part of fit.** Whether text matches a pattern depends on the value, which exists only in a run. The check answers what it can prove, and the place of entry holds the rest.

**Why one validator and one violation.** A fault that is described in another way at each place where it can arise has to be learned once for each place. One description lets an agent mend the fault from the message alone, wherever it arose.

**Why no value changes its type by itself.** A conversion that helps in one place hides a mistake in another: a boolean that equals 1, text that orders as a number. An author who wants a conversion writes it.

**Why fit has a direction.** A callee that takes more is safe for its callers, and one that gives more is safe for its readers. The other way round breaks them. The same two sentences decide a deployment and the version of a kind, so there is one rule to learn.
