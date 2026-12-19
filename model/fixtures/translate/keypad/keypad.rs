//! A door with a keypad: the right code unlocks it, three wrong codes in a
//! row block it until the code is entered again with the reset key.
//!
//! Hand-written Rust, a source for `qed translate` and for learning its
//! behaviour with `qed conform --learn` (step 18d).

/// The code that opens the door.
pub const CODE: u16 = 1234;
/// Wrong codes in a row before the keypad blocks.
const TRIES: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
    Locked,
    Unlocked,
    Open,
    Blocked,
}

pub struct Keypad {
    door: Door,
    failures: u8,
}

impl Keypad {
    pub fn new() -> Self {
        Keypad {
            door: Door::Locked,
            failures: 0,
        }
    }

    pub fn enter(&mut self, code: u16) -> bool {
        match self.door {
            Door::Locked if code == CODE => {
                self.failures = 0;
                self.door = Door::Unlocked;
                true
            }
            Door::Locked if self.failures + 1 >= TRIES => {
                self.failures = TRIES;
                self.door = Door::Blocked;
                true
            }
            Door::Locked => {
                self.failures += 1;
                true
            }
            _ => false,
        }
    }

    pub fn open(&mut self) -> bool {
        if self.door != Door::Unlocked {
            return false;
        }
        self.door = Door::Open;
        true
    }

    pub fn close(&mut self) -> bool {
        match self.door {
            Door::Open | Door::Unlocked => {
                self.door = Door::Locked;
                true
            }
            _ => false,
        }
    }

    pub fn reset(&mut self, code: u16) -> bool {
        if self.door == Door::Blocked && code == CODE {
            self.failures = 0;
            self.door = Door::Locked;
            return true;
        }
        false
    }
}
