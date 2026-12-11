"""A coffee machine: the water heats, cups are brewed, the drip tray fills.

Hand-written in the usual Python style, as a source for `qed translate`
(step 20d): no types beyond a few annotations, exceptions for commands
that do not apply.
"""

from enum import Enum, auto

# The tray holds the drips of eight cups.
MAX_CUPS_IN_TRAY = 8
READY_TEMPERATURE = 92
COLD = 20


class Phase(Enum):
    OFF = auto()
    HEATING = auto()
    READY = auto()
    BREWING = auto()
    TRAY_FULL = auto()


class InvalidCommand(Exception):
    """A command that does not apply in the current phase."""


class CoffeeMachine:
    """The controller of one machine."""

    def __init__(self):
        self.phase = Phase.OFF
        self.temperature = COLD
        self.cups = 0
        self.strong = False

    def power_up(self):
        if self.phase is not Phase.OFF:
            raise InvalidCommand("already on")
        self.phase = Phase.HEATING

    def heat(self, degrees: int):
        assert 1 <= degrees <= 10, "the heater gives 1 to 10 degrees a tick"
        if self.phase != Phase.HEATING:
            raise InvalidCommand("not heating")
        if self.temperature + degrees >= READY_TEMPERATURE:
            self.temperature = READY_TEMPERATURE
            self.phase = Phase.READY
        else:
            self.temperature += degrees

    def brew(self, strong: bool):
        if self.phase == Phase.READY and self.cups < MAX_CUPS_IN_TRAY:
            self.cups += 1
            self.strong = strong
            self.phase = Phase.BREWING
        else:
            raise InvalidCommand("not ready")

    def done(self):
        match self.phase:
            case Phase.BREWING:
                if self.cups >= MAX_CUPS_IN_TRAY:
                    self.phase = Phase.TRAY_FULL
                else:
                    self.phase = Phase.READY
            case _:
                raise InvalidCommand("not brewing")

    def empty_tray(self):
        if self.phase in (Phase.READY, Phase.TRAY_FULL):
            self.cups = 0
            self.phase = Phase.READY
        else:
            raise InvalidCommand("the tray is emptied when the machine is ready")

    def shut_down(self):
        self.phase = Phase.OFF
        self.temperature = COLD

    def _log(self, text):
        print(f"[coffee] {text}")
