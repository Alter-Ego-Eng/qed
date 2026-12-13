//! `Move … to M.` (step 32b): declarations go to another model, which the
//! model then uses; what stays is named by forward declaration; the
//! composed model declares the same elements.

use qed_model::tuml::{self, moving, workspace};

fn dir(files: &[(&str, &str)]) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!(
        "qed-moving-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&d).unwrap();
    for (name, text) in files {
        std::fs::write(d.join(name), text).unwrap();
    }
    d
}

const SHOP: &str = "Model Shop, version 1.
> A shop.

A Customer has:
  - name: text

A Size is one of: Small, Large.

An Item has:
> One line of an order.
  - size: Size
  - quantity: integer from 1 to 9

An Order has:
  - buyer: reference to Customer
  - lines: list of Item
";

fn moved(patch: &str) -> Result<moving::Moved, String> {
    let d = dir(&[("shop.tuml", SHOP)]);
    let mv = moving::of_patch(patch).unwrap().unwrap();
    moving::apply(&d.join("shop.tuml"), SHOP, &mv)
}

#[test]
fn a_move_creates_the_model_and_uses_it() {
    let m = moved(
        "Patch for Shop, version 1.\n\nMove Order, Item and Size to Orders.\n> The orders.\n",
    )
    .unwrap();
    assert!(m.created);
    assert!(m.target_file.ends_with("orders.tuml"));
    assert!(
        m.source_text
            .starts_with("Model Shop, version 1, uses Orders.\n")
    );
    assert!(!m.source_text.contains("An Order has"));
    // The order names the customer, which stays: by forward declaration.
    assert!(
        m.target_text.starts_with(
            "Model Orders, version 1.\n> The orders.\n\nA Customer is defined in Shop.\n"
        ),
        "{}",
        m.target_text
    );
    // A moved block keeps its description.
    assert!(
        m.target_text
            .contains("An Item has:\n> One line of an order.\n")
    );
    // The same elements, composed.
    let used = std::slice::from_ref(&m.target);
    let now = workspace::compose(&m.source, used);
    let before = tuml::parse(SHOP).unwrap();
    let mut a: Vec<_> = now.classes.iter().map(|c| c.id.clone()).collect();
    let mut b: Vec<_> = before.classes.iter().map(|c| c.id.clone()).collect();
    a.sort();
    b.sort();
    assert_eq!(a, b);
}

#[test]
fn what_stays_is_never_held_by_value() {
    let e = moved("Patch for Shop, version 1.\n\nMove Order to Orders.\n").unwrap_err();
    assert!(
        e.contains("Order.lines holds a Item by value, and Item stays in Shop"),
        "{e}"
    );
}

#[test]
fn what_moves_must_exist() {
    let e = moved("Patch for Shop, version 1.\n\nMove Basket to Orders.\n").unwrap_err();
    assert_eq!(
        e,
        "Shop declares no class, enumeration or association Basket"
    );
}

#[test]
fn a_move_is_a_patch_of_its_own() {
    let e =
        moving::of_patch("Patch for Shop, version 1.\n\nMove Size to Sizes.\n\nRemove Customer.\n")
            .unwrap_err();
    assert!(e.to_string().contains("a patch of its own"), "{e}");
    assert!(tuml::apply(SHOP, "Patch for Shop, version 1.\n\nMove Size to Sizes.\n").is_err());
}

#[test]
fn file_names_follow_the_model_name() {
    assert_eq!(moving::file_name("Machines"), "machines.tuml");
    assert_eq!(moving::file_name("StateMachines"), "state-machines.tuml");
}

#[test]
fn what_is_written_stays_as_written() {
    // Out of canonical order (an enumeration between classes), with a
    // second blank line: the move cuts and pastes the text as written.
    let shop = "Model Shop, version 1.\n> A shop.\n\nA Customer has:\n  - name: text\n\n\nA Size is one of: Small, Large.\n\nAn Item has:\n  - size: Size\n\nA Note has:\n  - text: text\n";
    let d = dir(&[("shop.tuml", shop)]);
    let mv = moving::of_patch("Patch for Shop, version 1.\n\nMove Item and Size to Items.\n")
        .unwrap()
        .unwrap();
    let m = moving::apply(&d.join("shop.tuml"), shop, &mv).unwrap();
    assert_eq!(
        m.source_text,
        "Model Shop, version 1, uses Items.\n> A shop.\n\nA Customer has:\n  - name: text\n\n\nA Note has:\n  - text: text\n"
    );
    assert_eq!(
        m.target_text,
        "Model Items, version 1.\n\nA Size is one of: Small, Large.\n\nAn Item has:\n  - size: Size\n"
    );
}
