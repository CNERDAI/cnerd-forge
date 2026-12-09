# UI Quality Rubric

Use this rubric during implementation and final review.

Score each relevant category from 0 to 3:

- 0 = broken / unacceptable
- 1 = weak / inconsistent
- 2 = good / production-acceptable
- 3 = polished / intentional

A production-ready interface should have no 0 scores and should normally average at least 2.

## 1. Purpose and hierarchy

- Screen purpose is immediately understandable.
- Primary action is obvious.
- Secondary information does not compete with primary information.
- Headings and sections form a logical scan path.

## 2. Typography

- Font family is consistent.
- Font sizes use a deliberate scale.
- Weights communicate hierarchy rather than randomness.
- Line height is readable.
- Long text remains comfortable to scan.

## 3. Color

- Colors map to semantic roles.
- Text remains readable.
- Accent color is used intentionally.
- Success/warning/error/danger are distinguishable.
- Near-duplicate colors are not proliferating.

## 4. Spacing and alignment

- Repeated components use repeated spacing.
- Related items are visually grouped.
- Major edges line up.
- There are no suspicious one-off offsets.
- The screen is neither cramped nor wastefully empty.

## 5. Components

- Existing components are reused.
- Similar controls look and behave alike.
- Button hierarchy is clear.
- Card/container usage is justified.
- Border radius and shadow usage are consistent.

## 6. Forms and input

- Labels are clear.
- Required/optional meaning is consistent.
- Validation appears near the problem.
- Error recovery preserves useful input.
- Disabled/loading states are understandable.

## 7. Navigation

- User location in the product is understandable.
- Back/close/cancel behavior is predictable.
- Navigation is not duplicated unnecessarily.
- Mobile/compact navigation remains usable.

## 8. Responsive behavior

- No unintended horizontal overflow.
- Text wraps intentionally.
- Tables, dialogs, and toolbars have small-screen behavior.
- Large screens do not create unreadably wide content.
- Mobile safe areas and desktop resize behavior are respected where relevant.

## 9. Interaction feedback

- Actions provide immediate feedback.
- Loading states prevent duplicate actions where needed.
- Success and error outcomes are visible.
- Hover/focus/pressed states are coherent.

## 10. Accessibility

- Interactive elements are identifiable.
- Keyboard/focus behavior works where applicable.
- Icon-only controls have accessible names.
- Important meaning is not color-only.
- Text and controls remain readable at expected scaling.

## 11. Iconography and imagery

- Icon family is consistent.
- Icon size/stroke feels coherent.
- Images have a purpose.
- Decorative media does not overpower the task.

## 12. Copy and terminology

- Labels use concrete, concise language.
- Same concept uses the same term throughout.
- Errors give useful recovery guidance.
- Empty states explain what to do next when useful.

## 13. Visual restraint

Check specifically for generated-UI excess:

- too many cards
- too many pills
- too many borders
- too many shadows
- random gradients/glows
- giant titles
- unnecessary centered content
- decorative animation
- excessive badges
- redundant helper text

If several are present without a product reason, simplify.

## 14. Product fit

The UI should feel appropriate for what the software does.

Examples:

- Field-service software should prioritize speed, legibility, large useful controls, offline/error clarity, and sunlight/touch usability.
- Business software should prioritize information hierarchy, predictable workflows, efficient forms, and dense-but-readable data.
- Consumer apps can use more visual personality but should remain understandable.
- Native desktop/mobile apps should respect platform expectations.
- Marketing pages can use stronger visual storytelling than operational screens.

Do not apply the same visual formula to every product.

## Final review

Before completion, identify:

1. The most visually distracting issue.
2. The most confusing usability issue.
3. The biggest inconsistency.
4. The biggest responsive risk.
5. The most likely accessibility problem.

Resolve the high-impact items before stopping.
