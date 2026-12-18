# Design systems and user interfaces (step 51)

Asked by the maintainer on 2026-12-18.

A generated interface should be ergonomic and good to look at, not merely
correct. Teams already state what good looks like in a **design system**:
tokens (colours, type scale, spacing, radii, elevation, motion),
components with their variants and states, layout rules, and accessibility
rules. qed should lift a whole design system into a model, couple it with
the interaction flows of each use case (IFML names, step 42b), and generate
interfaces in current front-end frameworks that follow the system by
construction.

## What the model states

- **A design system metamodel** (`model/self/design.tuml`). A design
  system is written as instances (step 38a):
  - tokens, with types (colour, dimension, font, duration, shadow) and
    aliases;
  - themes: light, dark and high contrast;
  - breakpoints;
  - components, with their parts, variants, sizes and states (hover,
    focus, disabled, error, loading);
  - patterns: forms, lists and tables, navigation, empty and error
    states.
  The W3C Design Tokens Community Group format is the exchange format.
- **Interaction flows** (step 42b). Each use case gets a state chart of
  screens, with IFML's view containers, view components, events, actions
  and navigation flows. Views come from the domain model by default: lists,
  details, and forms whose controls, ranges, lengths and enumerations
  match the services' validation. The model only overrides what differs.
- **The coupling.** A mapping states which component renders which kind of
  view or control: an enumeration with at most five values becomes a
  segmented control, more becomes a select; a measure becomes a number
  field with its unit (step 48); a list of objects becomes a table, or
  cards on narrow screens. The mapping is written once per design system,
  with defaults. A view overrides it by name.

## What the gate checks

What can be decided is checked, not left to taste:
- **Accessibility (WCAG 2.2).**
  - The contrast ratio of every text and background pair a theme
    produces, computed from the tokens.
  - Target sizes, and focus visible in every component state.
  - Every control has a label, and every error message is tied to its
    field.
  - Keyboard reachability follows from the state chart: every flow can
    be completed without a pointer.
- **Consistency.** Every dimension comes from the spacing and type scales.
  No colour is used outside the tokens. Every component state the flows
  can reach is designed: a form that can fail has an error state, and a
  list that can be empty has an empty state.
- **Flows.** Every view is reachable, every flow ends, and every form can
  submit a valid object (step 42b). Destructive actions ask for
  confirmation or can be undone.
- **Layout.** Each breakpoint has a layout. Reading order matches visual
  order. Text with its longest translation and its largest values (from
  lengths and ranges) still fits.

What cannot be decided (aesthetic quality) is helped, not claimed:
- patterns that follow published guidelines: hierarchy, alignment to a
  grid, density;
- screenshots of every screen and state at every breakpoint and theme, in
  the review page, before and after a change;
- visual regression tests in CI;
- a heuristic review of the screenshots (Nielsen's heuristics), recorded as
  hints, never as gate failures.

## Lifting a design system

Lifting starts from what teams already have, read deterministically
(step 18):
- token files (DTCG JSON, Style Dictionary);
- CSS custom properties, and Tailwind configuration;
- component libraries through their stories (Storybook: components,
  arguments, variants);
- exports from design tools (Figma variables and components exported to
  files, never read through an account).

What cannot be read with certainty is kept as marked assumptions for a
person to confirm. Published systems (Material, Fluent, Carbon, GOV.UK,
USWDS) are worth lifting as examples. Only their names and the lifted
models would be committed, under their licences; their documents never
are.

## What each target gets

Cartridges print the interface from the flows, the views and the design
system:
- a TypeScript front end, with the state charts as XState machines, a
  typed client from the OpenAPI description (step 39), and components from
  the team's library (React, Vue or Svelte; web components for neutrality);
- server-rendered pages from `rust-axum`, with progressive enhancement;
- tokens as CSS custom properties, or as the framework's theme;
- tests: Playwright runs that follow each state chart, accessibility
  checks (axe) on every state, and visual snapshots.

Native mobile and desktop come later, from the same models.

## Order of work

1. The design system metamodel, and tokens lifted from DTCG and CSS, with
   the contrast and scale checks in the gate.
2. Interaction flows per use case (42b), with views derived from classes.
3. The coupling of components to views and controls, and its defaults.
4. A first front-end cartridge with Playwright, axe and screenshot tests;
   screenshots in the review page.
5. Lifting components from Storybook and design-tool exports; a second
   framework.

## Progress

- 2026-12-18: planned. Depends on use cases (36), exposure (39), state
  charts for interfaces (42b) and measures (48).
