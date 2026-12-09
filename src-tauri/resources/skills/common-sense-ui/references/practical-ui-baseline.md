# Practical UI Baseline

Use this only when the project has no coherent existing design system.

## Spacing

Base unit: 4

Preferred spacing:

- 4
- 8
- 12
- 16
- 24
- 32
- 48
- 64

## Typography

Prefer platform/system font unless branding requires another family.

Suggested roles:

- caption: 12–13
- secondary/control: 14
- body: 15–16
- small heading: 18–20
- section heading: 20–24
- page title: 24–32
- display: 36+ only when appropriate

Keep weights limited and intentional.

## Shape

Use a small radius vocabulary:

- small
- standard
- large
- pill only for elements that logically use a pill shape

Do not create unique radii for every component.

## Color roles

Define semantic tokens before scattering literal colors:

- bg
- surface
- surface-muted
- text-primary
- text-secondary
- border
- primary
- primary-hover
- success
- warning
- danger
- info

Support light/dark themes through tokens if the product requires both.

## Controls

Keep control heights and padding consistent within each control family.

Use a clear action hierarchy:

- primary
- secondary
- tertiary
- destructive

## Layout

Prefer:

- predictable content containers
- deliberate max widths
- clear section gaps
- shared alignment lines
- responsive grid/flex behavior

Avoid:

- arbitrary absolute positioning
- repeated pixel nudges
- deeply nested containers
- full-width paragraphs on wide screens
