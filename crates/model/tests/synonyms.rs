//! Declared synonyms (step 37a): other names of classes and attributes,
//! read as the element wherever its name is, printed by the element's own
//! name in the canonical form and kept as written by `qed fmt`.

use qed_model::tuml;

const SHOP: &str = "Model Shop, version 1.

A Customer, also called Client or Patron, has:
  - email, also called mail address: text of at most 80 characters
  - credit: integer from 0 to 1000, initially 0

Rule \"short address\" for a Client:
  the length of the mail address is at most 80.

An Order has:
  - total: integer from 0 to 1000, initially 0

Association Places:
  - patron: Patron
  - orders: list of Order

The Client Ann has:
  - mail address: \"ann@example.org\"
  - credit: 5
";

/// The same model, with the elements' own names.
const PLAIN: &str = "Model Shop, version 1.

A Customer, also called Client or Patron, has:
  - email, also called mail address: text of at most 80 characters
  - credit: integer from 0 to 1000, initially 0

Rule \"short address\" for a Customer:
  the length of the email is at most 80.

An Order has:
  - total: integer from 0 to 1000, initially 0

Association Places:
  - patron: Customer
  - orders: list of Order

The Customer Ann has:
  - email: \"ann@example.org\"
  - credit: 5
";

#[test]
fn synonyms_read_as_the_element() {
    let m = tuml::parse(SHOP).unwrap();
    assert_eq!(m, tuml::parse(PLAIN).unwrap());
    assert_eq!(m.classes[0].synonyms, ["Client", "Patron"]);
    assert_eq!(m.classes[0].attrs[0].synonyms, ["mailAddress"]);
    assert_eq!(tuml::print(&m).unwrap(), PLAIN);
    assert_eq!(tuml::format(SHOP).unwrap(), SHOP);
}

#[test]
fn a_synonym_names_one_element() {
    for (from, to, why) in [
        (
            "also called Client or Patron,",
            "also called Client or Order,",
            "Order is already the name of an element",
        ),
        (
            "Association Places:",
            "An Item, also called Patron, has:\n  - price: integer from 0 to 10, initially 0\n\nAssociation Places:",
            "Patron is already another name of Customer",
        ),
        (
            "also called mail address:",
            "also called credit:",
            "\"credit\" already names an attribute of Customer",
        ),
    ] {
        assert!(SHOP.contains(from), "{from}");
        let all: Vec<String> = tuml::problems(&SHOP.replace(from, to))
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(all.iter().any(|e| e.contains(why)), "{to}: {all:?}");
    }
}

#[test]
fn an_enumeration_has_no_synonyms() {
    let e =
        tuml::parse("Model M, version 1.\n\nA Colour, also called Hue, is one of: Red, Blue.\n")
            .unwrap_err()
            .to_string();
    assert!(e.contains("an enumeration has no other names"), "{e}");
}

const OTHERS: &str = "Model Homes, version 1.

A Mode is one of: Off, Eco (also called Economy), Comfort.

A House has:
  - mode: Mode, initially Economy
  - storeys: integer from 1 to 3, initially 1

Rule \"usable\" for a House:
  for each room that the house contains, the area of the room is at least 4.

Rule \"warm\" for a House:
  the mode is equal to Comfort or the mode is equal to Economy or the area of the lobby is at least 1.

A Space has:
  - area: integer from 0 to 200, initially 12

Association Contains:
  - house: House
  - spaces, also called rooms: list of Space
  - the house contains the spaces

Association Hall:
  - home: House
  - hall, also called lobby: Space

A Heater has:
  - level: integer from 0 to 5, initially 0

State machine Run for a Heater:
  - states: Idle (initial, also called Waiting), Running (also called Active), Broken (final)
  - on start, Waiting becomes Active
  - on stop, Running becomes Idle
  - on fail, Active becomes Broken

The House Villa has:
  - mode: Economy
  - storeys: 2
";

#[test]
fn ends_states_and_values_are_read_by_their_other_names() {
    let m = tuml::parse(OTHERS).unwrap();
    let json = qed_model::canonical::to_string(&m).unwrap();
    // Each element is kept by its own name, with its other names.
    for (id, other) in [
        ("Mode.Eco", "Economy"),
        ("Contains.spaces", "rooms"),
        ("Hall.hall", "lobby"),
        ("Heater.Run.Running", "Active"),
        ("Heater.Run.Idle", "Waiting"),
    ] {
        assert!(json.contains(&format!("\"id\": \"{id}\"")), "{id}");
        assert!(json.contains(&format!("\"{other}\"")), "{other}");
    }
    // Uses by other names resolve to the elements.
    assert!(json.contains("\"literal\": \"Mode.Eco\""));
    assert!(json.contains("\"end\": \"Contains.spaces\""));
    assert!(json.contains("\"end\": \"Hall.hall\""));
    assert!(
        !json.contains("Mode.Economy")
            && !json.contains("Run.Active")
            && !json.contains("Run.Waiting")
    );
    // `qed fmt` keeps them as written.
    assert_eq!(tuml::format(OTHERS).unwrap(), OTHERS);
}

#[test]
fn patches_name_elements_by_their_other_names() {
    // A class and an attribute by other names.
    let m = tuml::apply(
        SHOP,
        "Patch for Shop, version 1.\n\nAdd:\n  A Client has:\n    - phone: text of at most 20 characters\n",
    )
    .unwrap();
    let customer = m.classes.iter().find(|c| c.name == "Customer").unwrap();
    assert!(customer.attrs.iter().any(|a| a.name == "phone"));
    assert_eq!(m.classes.len(), 2);
    // A value and a state by other names.
    let m = tuml::apply(
        OTHERS,
        "Patch for Homes, version 1.\n\nRemove from state machine Run for a Heater:\n  - on stop, Active becomes Waiting\n",
    )
    .unwrap();
    let heater = m.classes.iter().find(|c| c.name == "Heater").unwrap();
    assert_eq!(heater.statemachine.as_ref().unwrap().transitions.len(), 2);
}
