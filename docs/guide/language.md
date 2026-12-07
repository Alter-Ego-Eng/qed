# The model language

`.tuml` is a controlled natural language inspired by NRL (Natural Rule Language).
Its semantics are kept within OMG fUML, the semantics behind Alf. Three rules
shape it:

- **One spelling per meaning.** There are no synonyms and no optional words.
  `qed fmt` prints the canonical form.
- **One reading per sentence.** `and` and `or` are never mixed without
  parentheses, and arithmetic follows the usual precedence.
- **Names are words.** `item count` in the model is `itemCount` in the IR. The
  reserved words `a an the is not and or plus minus times negative to if then with
  set on true false` cannot appear inside a name.

The formal grammar is in [Grammar](../reference/grammar.md).

## Markdown

Models and patches may be decorated with Markdown, which LLMs tend to write
and which renders well. The decoration is layout, like spaces: it changes
nothing in the model, and `qed fmt` removes it.

```markdown
# Model **Shop**, version 1.

## A **Currency** is one of: `EUR`, `USD`.

An **Order** has:
* **total**: decimal
* *item count*: integer
```

- `#` to `######` at the start of a line, then a space: a heading marker. The
  heading's text must be model text (a free title such as `## Orders` would be
  lost by `qed fmt`, so it is an error).
- `*` at the start of a line, then a space: a list item, the same as `-`.
- `*`, `**`, `***`, `_`, `__` or `` ` `` around whole words: emphasis or code.

qed never guesses. A marker inside a word (`item_count`, `Or**der`), a marker
that is not closed on its line, or a marker that stands alone is an error at
its exact position. Text in quotes is literal: `"**vip**"` keeps its stars.

## Model header

```tuml
Model Shop, version 1.

A Currency is one of: EUR, USD.
```

## Enumerations

`A Currency is one of: EUR, USD.` Values start with a capital letter.

## Classes and attributes

```tuml
Model Library, version 1.

A Book has:
  - title: text
  - pages: integer
  - subtitle: optional text
  - tags: list of text
  - authors: one or more references to Author

An Author has:
  - name: text
```

| Written | Multiplicity | |
| --- | --- | --- |
| `title: text` | exactly one | |
| `subtitle: optional text` | zero or one | |
| `tags: list of text` | zero or more | |
| `authors: one or more Author` | one or more | |
| `reference to Author` / `references to Author` | | points to an existing Author instead of containing one; plural after `list of` and `one or more` |

Built-in types: `text`, `integer`, `decimal`, `boolean`, `identifier`.

## Inheritance and abstract classes

```tuml
Model Shapes, version 1.

A Shape is abstract and has:
  - label: text

A Circle is a kind of Shape and has:
  - radius: decimal

A Square is a kind of Shape.
```

## Rules

```tuml
Model Shop, version 1.

An Order has:
  - total: decimal
  - item count: integer

Rule "small orders" for an Order:
  (the total is at most 100 and the item count is at most 3) or the total is equal to 0.
```

| Phrase | Meaning |
| --- | --- |
| `is equal to`, `is not equal to` | =, ≠ |
| `is greater than`, `is less than` | >, < |
| `is at least`, `is at most` | ≥, ≤ |
| `plus`, `minus`, `times`, `negative` | arithmetic; `times` binds tighter |
| `and`, `or`, `not ( … )` | never mixed without parentheses |
| `the item count` | an attribute, or a parameter of the event |
| `EUR`, `12`, `2.50`, `"text"`, `true`, `false` | literals |

Rule names are lowercase words in quotes.

## State machines

```tuml
Model Shop, version 1.

An Order has:
  - total: decimal
  - paid amount: decimal

State machine Lifecycle for an Order:
  - states: Draft (initial), Paid, Cancelled (final)
  - on pay with amount (decimal), Draft becomes Paid if the amount is equal to the total, then set the paid amount to the amount
  - on cancel, Draft becomes Cancelled
```

A transition is: `on <event> [with <parameter> (<type>) and …], <Source> becomes
<Target> [if <condition>] [, then set the <attribute> to <value> and …]`.
Exactly one state is `(initial)`.

## Associations

```tuml
Model Shop, version 1.

A Customer has:
  - name: text

An Order has:
  - total: decimal

Association Places:
  - customer: Customer
  - orders: list of Order
```

## Planned extensions

These come from the research ([design report](../research/llm-model-driven-generation.md)):
- inline constraints on attributes (`- total: decimal, at least 0`)
- grouped transitions (`Draft or Placed becomes Cancelled`)
- `Note:` descriptions stored in the model
- navigation and quantifiers (`the name of the customer`, `every order …`)
- packages and imports across files
