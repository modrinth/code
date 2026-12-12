# Surface System

Use `surface-*` variables to show UI elevation and separation. The scale starts at the page base and ends at strong strokes.

## Layers

| Token       | Use                                                               |
| ----------- | ----------------------------------------------------------------- |
| `surface-1` | Use for the page background.                                      |
| `surface-2` | Use for raised surfaces, table rows, and standard card backgrounds. |
| `surface-3` | Use for header bands, inputs, dropdowns, and card hover states.    |
| `surface-4` | Use for standard strokes, outlines, and table outlines.            |
| `surface-5` | Use for strong strokes that need more separation.                  |

## Strokes

Use `surface-4` for standard outlines and dividers. Use it for table borders and row separators.

Use `surface-5` for modal frames, strong separators, and hover states above `surface-4`.

## Backgrounds

Use `surface-1` for page backgrounds. Use `surface-2` for standard raised content.

Use `surface-3` for header strips, inputs, and temporary elevation. A hover state is an example of temporary elevation.

Use `surface-4` only for controls or badges that must appear above adjacent content.

Do not use legacy aliased background variables in new UI. Use explicit `bg-surface-*` and `border-surface-*` utilities.

These utilities show the intended layer in the component.

Unchecked checkboxes use the theme-aware `bg-checkbox-bg` utility (`--color-checkbox-bg`): `surface-4` in light and OLED modes, and `surface-2` in dark and retro modes. Their border remains `border-surface-5` in all modes.

## Card Surfaces

Use `card-surface` for card containers instead of repeating their surface classes. It provides `rounded-2xl`, a 1px solid `border-surface-4`, `bg-surface-3`, and the shared card shadow. Keep padding, spacing, positioning, and layout separate.

The class is defined in Tailwind's components layer, so regular utilities override its defaults. Preserve the intended elevation and styling with explicit overrides:

```vue
<section class="card-surface bg-surface-2 p-4">
	<!-- Card content -->
</section>
```

Use overrides such as `border-surface-5`, `border-0`, or `rounded-xl` where appropriate. Responsive variants such as `md:card-surface` apply the card treatment only at that breakpoint. `shadow-card` is also available when only a shadow is needed.

Cards directly on a page's `surface-1` background should retain the card shadow. Cards inside modals or nested in an already raised card should generally use `card-surface shadow-none`; keep their borders, backgrounds, and radii as needed.

Choose elevation at the caller when a component is reused in page and modal contexts. If its surface is internal and caller classes cannot reach it, expose a targeted `noShadow` prop rather than removing its default shadow. Do not suppress all shadows with a modal descendant selector: modal frames, popovers, and tooltips keep their own elevation.

Do not apply `card-surface` to ordinary inputs, buttons, avatars, tooltips, or modal frames. Legacy `.base-card`, `.card`, `.universal-card`, and `.navigation-card` classes also provide layout or form styling; they remain supported separately.

## Text

| Class            | Use                              |
| ---------------- | -------------------------------- |
| `text-contrast`  | Primary headings                 |
| `text-primary`   | Default body text                |
| `text-secondary` | Reduced emphasis, secondary info |

## Brand and Semantic Colors

Not every color is exposed as a Figma variable. `packages/assets/styles/variables.scss` holds the full set, with light, dark, and OLED variants.

- `bg-{color}`, `text-{color}`, and similar utilities use the primary brand colors.
- `bg-{color}-highlight` is the 25% opacity semantic highlight.

The palette provides red, orange, green, blue, purple, and gray, each in shades 50 to 950. Platform colors such as fabric, forge, quilt, and neoforge also exist.

All frontend packages share the Tailwind preset at `packages/tooling-config/tailwind/tailwind-preset.ts`. Each package's `tailwind.config.ts` extends it.
