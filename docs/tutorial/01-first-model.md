# Tutorial: your first model

This tutorial writes a small shop model, formats it, turns it into IR, and shows
the errors qed reports. Every command here works today.

## 1. Write the model

Create `shop.tuml`:

```tuml
Model Shop, version 1.

A Currency is one of: EUR, USD.

An Order has:
  - total: decimal
  - item count: integer
  - paid amount: decimal
  - currency: Currency

Rule "non negative total" for an Order:
  the total is at least 0.

State machine Lifecycle for an Order:
  - states: Draft (initial), Placed, Paid, Cancelled (final)
  - on place, Draft becomes Placed if the item count is greater than 0
  - on pay with amount (decimal), Placed becomes Paid if the amount is equal to the total, then set the paid amount to the amount
  - on cancel, Placed becomes Cancelled
```

Read it aloud: it says what an Order has, the rule it must respect, and how it
moves from state to state.

## 2. Format it

```sh
qed fmt shop.tuml
```

`qed fmt` rewrites the file in its one canonical spelling: indentation, blank
lines between declarations, "a" or "an". Reviews then show only real changes.
`qed fmt --check` fails if a file is not canonical, which is what CI runs.

## 3. Look at the IR

```sh
qed parse shop.tuml
```

This prints the canonical IR JSON that every tool consumes: the Lean gate, the
diagram exporter and the generators. Names become identifiers ("item count"
becomes `itemCount`), and every element gets a qualified id such as
`Order.Lifecycle.Paid`.

## 4. Make mistakes on purpose

Change the rule to `the total is at least 0 and the total is at most 100 or the
item count is equal to 0` and run `qed parse` again:

```text
qed: shop.tuml: line 12, column 56: "and" and "or" cannot be mixed without parentheses: group the parts with ( )
```

qed refuses to guess. Write `(… and …) or …` and the rule has exactly one reading.

Refer to an attribute that does not exist, such as `the discount is at least 0`:

```text
qed: shop.tuml: line 12, column 7: Order has no attribute "discount"
```

## Next steps (planned)

- Verify the model with the Lean gate and read its diagnostics.
- Change the model with a patch and review the diagram diff.
- Generate a service for the `local` profile.
