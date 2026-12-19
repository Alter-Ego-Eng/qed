//! A kettle: it fills, heats to boiling, and keeps warm for a while.
//!
//! Hand-written in the usual Rust style, as a source for `qed translate`
//! (step 18d): an enumeration of states, a structure that holds one, and
//! methods that `match` on it and refuse with `Err` what does not apply.

/// The water a kettle holds, in decilitres.
pub const CAPACITY: u8 = 17;
/// Boiling, in degrees Celsius.
const BOILING: u8 = 100;
const ROOM: u8 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Empty,
    Filled,
    Heating,
    KeepingWarm,
}

/// Why a command was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    NotNow,
    TooMuch,
}

pub struct Kettle {
    mode: Mode,
    water: u8,
    temperature: u8,
    warm_minutes: u16,
    whistle: bool,
}

impl Kettle {
    pub fn new() -> Self {
        Kettle {
            mode: Mode::Empty,
            water: 0,
            temperature: ROOM,
            warm_minutes: 0,
            whistle: false,
        }
    }

    pub fn fill(&mut self, decilitres: u8) -> Result<(), Refusal> {
        match self.mode {
            Mode::Empty | Mode::Filled => {
                if decilitres == 0 || self.water + decilitres > CAPACITY {
                    return Err(Refusal::TooMuch);
                }
                self.water += decilitres;
                self.mode = Mode::Filled;
                Ok(())
            }
            _ => Err(Refusal::NotNow),
        }
    }

    pub fn switch_on(&mut self, whistle: bool) -> Result<(), Refusal> {
        if self.mode != Mode::Filled {
            return Err(Refusal::NotNow);
        }
        self.whistle = whistle;
        self.mode = Mode::Heating;
        Ok(())
    }

    /// One tick of the heater.
    pub fn tick(&mut self, degrees: u8) -> bool {
        match self.mode {
            Mode::Heating if degrees >= 1 && degrees <= 10 => {
                if self.temperature + degrees >= BOILING {
                    self.temperature = BOILING;
                    self.warm_minutes = 0;
                    self.mode = Mode::KeepingWarm;
                } else {
                    self.temperature += degrees;
                }
                true
            }
            Mode::KeepingWarm => {
                if self.warm_minutes >= 30 {
                    self.temperature = ROOM;
                    self.mode = Mode::Filled;
                } else {
                    self.warm_minutes += 1;
                }
                true
            }
            _ => false,
        }
    }

    pub fn pour(&mut self) -> Result<(), Refusal> {
        match self.mode {
            Mode::Filled | Mode::KeepingWarm => {
                self.water = 0;
                self.temperature = ROOM;
                self.mode = Mode::Empty;
                Ok(())
            }
            Mode::Empty | Mode::Heating => Err(Refusal::NotNow),
        }
    }

    pub fn is_hot(&self) -> bool {
        self.temperature >= 90
    }

    fn log(&self, text: &str) {
        eprintln!("[kettle] {text}");
    }
}

impl Default for Kettle {
    fn default() -> Self {
        Self::new()
    }
}
