# UI Design Details

Consult only the sections relevant to the affected interface. Preserve the product's existing design language.

## Visual hierarchy

Every screen should have a deliberate hierarchy:

1. Screen or page identity
2. Essential context
3. Primary action
4. Main content
5. Secondary actions
6. Supporting or low-priority information

Do not give every element equal visual weight.

Use size, weight, spacing, grouping, contrast, and placement to communicate hierarchy before adding decoration.

Avoid:

- multiple competing primary buttons
- giant headings for routine screens
- oversized empty hero areas in productivity interfaces
- centered layouts when left-aligned scanning is more natural
- unnecessary explanatory paragraphs
- excessive badges, chips, pills, cards, or separators

## Typography

Use the project's established font family first.

If no font system exists:

- Prefer the platform/system font or one highly readable product font.
- Use no more than two font families unless the brand explicitly requires more.
- Keep the type scale small and predictable.
- Prefer a limited weight set such as regular, medium/semibold, and bold.
- Keep body text comfortably readable.
- Use tighter line-height for headings and more relaxed line-height for body text.
- Avoid tiny gray text for important information.
- Avoid fake hierarchy created only through color.
- Avoid arbitrary one-off font sizes.

A practical default web scale when no system exists:

- Caption/supporting: 12–13
- Secondary/control text: 14
- Body: 15–16
- Small heading: 18–20
- Section heading: 20–24
- Page title: 24–32
- Hero/display: 36+ only when the product genuinely needs a hero

These are defaults, not mandatory values. Respect platform norms and the existing product.

## Spacing and alignment

Use a consistent spacing system.

When no system exists, prefer a 4px base rhythm with common values such as:

`4, 8, 12, 16, 24, 32, 48, 64`

Rules:

- Align edges intentionally.
- Equal relationships should use equal spacing.
- Increase spacing between unrelated groups.
- Do not solve layout problems with arbitrary offsets or repeated magic numbers.
- Avoid both cramped controls and excessive dead space.
- Keep forms visually grouped and easy to scan.
- Keep content widths readable; do not stretch long text across huge displays.
- Prefer grid/flex/layout systems over pixel nudging.

When something looks "slightly off", check alignment and spacing before adding more styling.

## Color

Use color by semantic role, not by random component choice.

Prefer roles such as:

- background
- surface
- surface-muted
- text-primary
- text-secondary
- border
- accent/primary
- success
- warning
- danger
- info

Rules:

- Reuse the existing palette.
- Keep one dominant accent color unless the brand requires more.
- Maintain strong text/background contrast.
- Do not use color as the only indicator of meaning.
- Keep disabled states readable.
- Use danger colors only for destructive/error meaning.
- Avoid gratuitous gradients, glow effects, neon accents, or glassmorphism unless they match the product's visual language.
- Do not introduce near-duplicate grays and slightly different accent colors without reason.

## Components

Use a small, consistent component vocabulary.

### Buttons

Use an intentional hierarchy:

- Primary: the main action
- Secondary: important alternative
- Tertiary/ghost/text: low-emphasis action
- Destructive: dangerous action

Do not create several visually different versions of the same action type.

Keep height, padding, radius, icon placement, loading behavior, and disabled behavior consistent.

### Forms

- Use visible labels when meaning is not unmistakable.
- Keep labels, helper text, errors, and inputs aligned.
- Put validation near the field that needs attention.
- Preserve user input after validation errors.
- Mark required fields consistently.
- Use sensible defaults when safe.
- Avoid forms that ask for information the product already knows.

### Cards and containers

Do not put everything in a card.

Use a card only when grouping, separation, interaction, or elevation is meaningful.

Avoid stacking:
`page background -> giant card -> nested card -> inner card`

Prefer whitespace and typography for grouping when sufficient.

### Icons

- Use one icon family/style within a product area.
- Keep stroke weight and visual size consistent.
- Do not mix emoji, filled icons, outline icons, and random SVG styles unless intentional.
- Pair unfamiliar icons with labels.
- Do not use an icon when a short text label is clearer.

## Borders, radius, and shadows

Use restraint.

- Keep border radius values consistent.
- Prefer one or two normal radii plus an intentional pill style if needed.
- Do not round every object into a pill.
- Use subtle borders or surface contrast before heavy shadows.
- Shadows should indicate elevation or separation, not decorate every component.
- Avoid inconsistent shadow direction, blur, and intensity.

## Layout and responsiveness

Design for the supported viewport range, not only the current screenshot.

- No accidental horizontal scrolling.
- No clipped controls or text.
- Navigation must remain usable at smaller widths.
- Long labels must wrap or truncate intentionally.
- Tables need an intentional small-screen strategy.
- Dialogs must fit the viewport.
- Respect safe areas and system UI on mobile.
- Desktop windows should tolerate resizing when the platform allows it.
- Touch targets must be comfortably usable on touch devices.

Use the project's breakpoints when they exist. Do not introduce arbitrary breakpoints unless necessary.

## Interaction states

Interactive components should account for relevant states:

- default
- hover
- pressed/active
- keyboard focus
- disabled
- loading
- success
- warning
- error
- empty/no-data

Do not leave the user wondering whether an action started or completed.

For longer operations, show progress or a clear busy state and prevent accidental duplicate submission.

## Accessibility and usability

Accessibility is part of UI quality.

- Use semantic controls when possible.
- Preserve keyboard navigation for web/desktop.
- Make focus visible.
- Provide accessible names for icon-only controls.
- Maintain readable contrast.
- Do not rely only on color to communicate state.
- Support text scaling where the platform expects it.
- Avoid unnecessary motion and respect reduced-motion behavior when applicable.
- Keep destructive actions clearly differentiated and harder to trigger accidentally.

## Microcopy

Write interface text for the user, not the developer.

Prefer:

- short labels
- concrete verbs
- plain language
- specific errors
- useful empty-state guidance

Avoid:

- implementation jargon
- verbose instructions for obvious controls
- vague errors such as "Something went wrong" when a more useful recovery message is available
- inconsistent terminology for the same object or action

One concept should have one name throughout the product.

## AI-generated UI failure patterns to actively prevent

When implementing UI with generative AI, specifically watch for:

- random font sizes and weights
- inconsistent padding between similar components
- slightly different colors for the same semantic role
- too many cards
- too many rounded pills
- random gradients and glows
- excessive shadows
- oversized headers
- weak information hierarchy
- centered everything
- excessive explanatory copy
- multiple competing primary actions
- inconsistent icons
- components recreated instead of reused
- one-off CSS/style overrides
- hard-coded colors repeated across files
- magic positioning offsets
- desktop-only layouts
- missing empty/loading/error states
- placeholder content that hides real layout problems
- overly animated transitions
- generic "AI SaaS" appearance that ignores the product's purpose or brand

Do not accept these patterns simply because the generated UI is technically functional.

## AI feature interfaces

When the product itself contains AI features:

- Make it clear when content is generated versus directly entered by the user when that distinction matters.
- Show an understandable working/loading state.
- Provide retry/recovery when generation fails.
- Preserve user edits when regenerating content where practical.
- Do not silently overwrite meaningful user work.
- Make copy/save/apply actions obvious.
- Keep AI controls subordinate to the user's actual task; do not make "AI" the visual centerpiece unless the product is explicitly AI-first.

## Platform awareness

Follow the conventions of the target platform.

### Web

Favor responsive layout, semantic HTML, keyboard/focus support, predictable browser behavior, and reusable design tokens/components.

### iOS / macOS

Respect safe areas, native interaction expectations, platform typography and spacing behavior, window/device sizing, and familiar control patterns unless the product intentionally uses a custom design system.

### Android

Respect system navigation, touch behavior, device variation, and the project's Material/custom design conventions.

### Windows

Respect resizable windows, pointer/keyboard use, native interaction expectations, and the project's chosen desktop design language.

Do not make a native app look like a web page wrapped in a window unless that is an explicit design choice.
