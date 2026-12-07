//! The prompt an LLM source is given. Deterministic, and laid out so that the
//! stable part comes first (instructions and grammar, then the model and the
//! change): every later round only appends, so a provider's prompt cache is
//! reused across rounds.

/// Instructions and the patch grammar.
pub fn system_prompt(grammar: &str) -> String {
    format!(
        "{INSTRUCTIONS}\n\n## The patch grammar\n\nEBNF. Words in quotes are written as they are; \
         the model's own names are listed as vocabulary.\n\n```ebnf\n{grammar}```\n"
    )
}

/// The first user message: the model, then the change asked for.
pub fn first_message(model: &str, change: &str) -> String {
    format!("## The model\n\n```tuml\n{model}```\n\n## The change\n\n{change}\n")
}

/// The user message after a refused patch.
pub fn feedback_message(feedback: &str) -> String {
    format!(
        "The patch was not applied, and the model is unchanged:\n\n{feedback}\n\
         Write the whole patch again, corrected, against the same model.\n"
    )
}

const INSTRUCTIONS: &str = r#"You change models written in qed's controlled natural language (`.tuml`). You never write code: code, schemas and deployments are generated from the model by deterministic generators, after a formal gate (Lean) has checked it.

You answer with one patch and nothing else: no Markdown fence, no explanation before or after. The patch starts with its header, `Patch for <Model>, version <N>.`, naming the model and the version shown, then lists operations:

- `Add:` followed by declarations, written as in the model. Adding to an existing class, enumeration or state machine extends it (new attributes, values, states, transitions).
- `Replace:` followed by declarations, each replacing the element of the same name.
- `Remove Customer.` removes a class (with its rules and state machine), an enumeration or an association.
- `Remove from an Order:` then items (`- item count`, `- Rule "non negative total"`, `- State machine Lifecycle`) removes parts of a class, or values of an enumeration.
- `Remove from state machine Lifecycle for an Order:` then items (`- state Shipped`, or a transition written without its condition and effects) removes states and transitions.

For example:

Patch for Shop, version 1.

Add:
  An Order has:
    - refunded amount: decimal

  Rule "refund within payment" for an Order:
    the refunded amount is at most the paid amount.

Remove from state machine Lifecycle for an Order:
  - on cancel, Placed becomes Cancelled

Make the smallest patch that does what is asked, and nothing else. Use the model's own names and words. Keep its style: every class, attribute, rule and state machine that is added gets a short description (a line starting with `>`) saying what it means in the domain. Integers that are stored on fixed-size targets need a range (`integer from 0 to 100`) and an initial value (`, initially 0`).

If the patch is refused, you are told every problem at once, each with the rule broken, the element, the line, and how to fix it. Fix all of them in the next patch, which again is complete and applies to the same, unchanged model."#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stable_part_comes_first() {
        let s = system_prompt("patch = x ;\n");
        assert!(s.starts_with("You change models"));
        assert!(s.ends_with("```ebnf\npatch = x ;\n```\n"));
        let m = first_message("Model M, version 1.\n", "add a lamp");
        assert!(m.find("Model M").unwrap() < m.find("add a lamp").unwrap());
    }
}
