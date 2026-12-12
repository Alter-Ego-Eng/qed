# A change, step by step

This page follows one change to the infusion pump
([`model/domain/pump.tuml`](../../model/domain/pump.tuml)) from a request
in plain words to checked C and Rust. It is the recorded session
[`model/sessions/pump-bolus`](../../model/sessions/pump-bolus): the patches
were written by hand to replay the mistakes an LLM typically makes, and CI
replays the session byte for byte (`scripts/check-sessions.sh`). The
session starts from the committed model and ends with
[`result.tuml`](../../model/sessions/pump-bolus/result.tuml); the committed
pump does not have the bolus. Every output below is what qed prints for
it.

```mermaid
flowchart LR
  R["Request"] --> P1["Round 1:<br/>invalid"]
  P1 --> P2["Round 2:<br/>2 range errors"]
  P2 --> P3["Round 3:<br/>1 range error"]
  P3 --> P4["Round 4:<br/>passes"]
  P4 --> V["Review page"]
  V --> G["C and Rust"]
  G --> C["818 derived tests"]
```

## The request

> While the pump is running, let the nurse give a bolus: an extra dose of
> up to 50 (5 ml), taken from the remaining volume and counted as
> delivered.

```sh
qed change model/domain/pump.tuml --request "While the pump is running, ..." \
  --claude --transcript bolus.json --review bolus.md
```

With `--claude` the patches come from Claude; with `--command CMD`, from
any program; the session replays its recorded patches.

## Round 1: the grammar

```text
Patch for Pump, version 1.

Add:
  State machine Therapy for a Pump:
    - on bolus with amount (integer between 1 and 50), Running becomes Running, then set the remaining to the remaining minus the amount and set the delivered to the delivered plus the amount
```

Ranges are written `from 1 to 50`. The patch is refused before the gate,
with the position:

```text
the patch, line 5, column 37: expected ")", found "between".
```

In an editor, completion offers only `from` at that position, and the
grammar given to the LLM (`qed grammar patch`) allows nothing else.

## Round 2: the gate finds two overflows

The amount now has a valid range, but nothing keeps the remaining volume
above zero or the delivered volume within its range. The gate reports both
at once, each with a fix computed from the ranges:

```text
Error R.EffectRange: Pump.Therapy[Running->Running on bolus]
the remaining may become anything from negative 50 to 4999, outside its range (from 0 to 5000).
Fix: add the condition "if the remaining is at least 50" before ", then".

Error R.EffectRange: Pump.Therapy[Running->Running on bolus]
the delivered may become anything from 1 to 5050, outside its range (from 0 to 5000).
Fix: add the condition "if the delivered is at most 4950" before ", then".
```

## Round 3: a condition the gate cannot use

The proposer wrote `if the remaining is greater than the amount and the
delivered is at most 4950`. That is correct, but the range analysis does
not relate two values, so it cannot conclude that the subtraction stays
above 0. The gate says so and gives the condition it can check:

```text
the remaining may become anything from negative 50 to 4999, outside its range (from 0 to 5000).
Fix: add "and the remaining is at least 50" to its condition (in parentheses if it uses "or").
```

## Round 4: accepted

```text
  - on bolus with amount (integer from 1 to 50), Running becomes Running if the remaining is greater than 50 and the delivered is at most 4950, then set the remaining to the remaining minus the amount and set the delivered to the delivered plus the amount
    > An extra dose given by the nurse, taken from the remaining volume. More than 50 must remain, so a bolus never ends the infusion.
```

The model file is rewritten only now, in canonical form. The transcript
records the four rounds, their outcomes and the rules broken.

## The review page

`qed diff model/domain/pump.tuml NEW.tuml --impact --profile embedded`
(or `--review` on `qed change`) gives what a reviewer reads, starting with
the request as the rationale:

```text
Why (as requested): While the pump is running, let the nurse give a bolus: ...

Impact on generated code:
| Profile  | Cartridge   | Files changed | Lines + | Lines − |
| embedded | c-embedded  | 2             | 66      | 0       |
| embedded | rust-no-std | 1             | 34      | 0       |

Interfaces changed (what depends on them must follow): embedded/c-embedded/pump.h.

Hazards: no hazard found

Changes:
- 🟩 add the transition "on bolus with amount (integer from 1 to 50), Running becomes Running" to Pump
```

Then the model's diff and the class and state diagrams before and after,
with the new transition marked. On a pull request, the `model review`
workflow posts the same page as a comment.

## The generated C

One line of model gives 66 lines of C and 34 of Rust
(`qed gen embedded --model result.tuml --out out/`). The C function carries
an ACSL contract, of the kind CI proves with Frama-C for the committed
models (`scripts/check-frama-c.sh`). It checks the pointer and the
range of the parameter, computes on a copy, and commits it only if every
rule of the model still holds:

```c
pump_status_t pump_bolus(pump_t *self, int32_t amount)
{
    pump_status_t status = PUMP_NOT_ALLOWED;
    if (self == NULL) {
        status = PUMP_INVALID_ARGUMENT;
    } else if ((amount < 1) || (amount > 50)) {
        status = PUMP_OUT_OF_RANGE;
    } else {
        pump_t next = *self;
        if ((self->therapy == PUMP_THERAPY_RUNNING)
            && (((int32_t)self->remaining > 50) && ((int32_t)self->delivered <= 4950))) {
            /* Pump.Therapy[Running->Running on bolus] */
            const int32_t remaining_value = (int32_t)self->remaining - amount;
            next.remaining = (uint16_t)remaining_value;
            const int32_t delivered_value = (int32_t)self->delivered + amount;
            next.delivered = (uint16_t)delivered_value;
            next.therapy = PUMP_THERAPY_RUNNING;
            status = PUMP_OK;
        } else if (self->therapy == PUMP_THERAPY_RUNNING) {
            /* bolus in Running: no condition holds */
            status = PUMP_REFUSED;
        } else {
            /* Pump.Therapy: bolus is not allowed in this state */
            status = PUMP_NOT_ALLOWED;
        }
        ...
```

The comment `Pump.Therapy[Running->Running on bolus]` is the element's
identifier: `qed trace` maps a compiler or MISRA finding on that line back
to the model.

## Checked behaviour

```text
$ qed conform out/c-embedded --model result.tuml
Pump: 818 tests, 38426 steps, 15/15 transitions fired
Pump: the C behaves as the model on every step
$ qed conform out/rust-no-std --model result.tuml
Pump: 818 tests, 38426 steps, 15/15 transitions fired
Pump: the Rust behaves as the model on every step
```

The tests are derived from the model: every reachable combination of
state, event, outcome and values, with each parameter one below, at and
one above each end of its range and in the middle, then seeded random
walks. If someone edits the generated C so that it
differs, `qed conform` prints the shortest sequence of events that shows
it, and `qed lift` turns an edit that the model can express into a patch.

## What it took

| | |
| --- | --- |
| Model written | 2 lines (a transition and its description) |
| Rounds | 4: 1 invalid, 2 refused by the gate, 1 accepted |
| Generated | 66 lines of C and 34 of `no_std` Rust (the `embedded` profile) |
| Checks | grammar, Lean gate, 818 derived tests on the C and on the Rust |
