# Measures

A length, an area or a flow is not just a number: it has a unit. A
**measure** states it, and the gate checks that values of different units
are never added, compared or set to one another (step 48, brought forward
for building design, step 49).

```tuml
Model Rooms, version 1.

A Room has:
> A room of a house.
  - width: measure in millimetres from 600 to 12000, initially 3000
  - depth: measure in millimetres from 600 to 12000, initially 3000
  - floor: measure in square metres from 1 to 200, initially 9
  - doors: integer from 0 to 4, initially 1

Rule "not too narrow" for a Room:
  the width is at least 900 and the width is at most the depth times 3.
> 900 here is 900 millimetres: a number written in a model takes the unit of
> what it is compared with.

State machine Life for a Room:
  - states: Planned (initial), Built (final)
  - on widen with extra (measure in millimetres from 0 to 600), Planned becomes Built if the width is at most 11400, then set the width to the width plus the extra
```

## Writing a measure

`measure in UNIT`, then a range and an initial value like any integer. A
measure holds whole numbers of its unit: choose the unit of the precision
you need (millimetres, not metres, for a wall). Decimal measures with a
resolution come with the rest of step 48.

Units are named in the plural, as in a sentence, and composed:
- `square` and `cubic` before a length: `square metres`, `cubic metres`;
- `per` before a unit in the singular: `millilitres per hour`,
  `metres per second`.

The names come from the unit catalogue `model/units/units.tuml`, itself a
model of instances: lengths (millimetres to kilometres), volumes
(millilitres, litres), masses, times (milliseconds to days), currents,
temperatures in kelvins, amounts, luminous intensities, plane angles in
degrees, frequencies, forces, pressures, energies, powers, voltages and
resistances. A misspelled unit is refused with the nearest names. Degrees
Celsius and Fahrenheit, whose zero is not zero, come later with affine
units.

## What the gate checks

The gate (catalogue entries `U.Mismatch` and `U.Set`) reads the unit of
every value in rules, conditions, effects and derived values:
- an attribute or parameter has its unit; another integer or decimal, and
  the number of a list, is a plain number;
- a number written in the model takes the unit it is used with;
- a product has the product of the units: millimetres times millimetres are
  square millimetres;
- a sum, a difference, a comparison or a choice between two values of
  different units is refused, and so is setting an attribute to a value of
  another unit.

Two units are the same when they measure the same quantity at the same
size. Millimetres and metres measure the same quantity at different sizes:
the gate refuses to compare them, with a hint to convert. Square metres and
millimetres measure different quantities and never meet.

```
error[U.Mismatch] Room.span: compares millimetres with metres: the same quantity in two units
error[U.Set] Room.Life[Planned->Built on build]: sets the floor, in square metres, to a value in metres
```

Conversions between units of one quantity (`the width in metres`), with
the rounding stated where precision is lost, come next.

## In generated code

A measure is an integer of its range on every target, as before: services
store it as an integer column, and embedded C as a fixed-width integer. The
unit is part of the model and of its IR (`unit` on attributes and
parameters, [IR schema](../reference/ir.v1.schema.json)), so command
cartridges and readers of the JSON contract receive it.
