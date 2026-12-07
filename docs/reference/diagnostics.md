# Diagnostics

## Parser errors (today)

`line L, column C: message`, for example
`line 12, column 7: Order has no attribute "discount"`.

## Gate diagnostics (planned format)

Designed from the research on repair loops (see
[Research](../research/llm-model-driven-generation.md)). Every problem is
reported in one pass:

```json
{
  "element": "Order.Lifecycle.Refunded",
  "rule": "SM.Reachable",
  "severity": "Error",
  "message": "state Refunded cannot be reached from Draft",
  "expected": "a transition into Refunded",
  "actual": "no transition targets Refunded",
  "hint": "add a transition such as: on refund, Paid becomes Refunded",
  "cause": null
}
```

- Diagnostics are deduplicated and ordered with root causes first. Likely
  follow-on errors point to their root cause through `cause`.
- Each one is rendered as JSON for tools and as Markdown for people.
- Fix hints are deterministic: the same mistake always gets the same hint.
