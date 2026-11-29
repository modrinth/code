# Modrinth Desktop App — iOS 26 Liquid Glass UI Theme Plan & Spec

## 1. Approved Scope & Design Decisions (Gate 1)

- **Target Scope:** Modrinth Desktop App (`apps/app-frontend`) ONLY, plus a single optional `<slot name="after-color-theme" />` in `packages/ui/src/layouts/shared/appearance-settings/layout.vue`. Zero changes to `apps/frontend` (website) or `packages/app-lib` (Rust/SQLite).
- **Zero Regression Contract:** When `Theme = Default` (`html[data-ui-theme="default"]`), 100% of original Modrinth UI, images, icons, colors, and animations remain untouched. Every Liquid Glass CSS rule is strictly scoped under `html[data-ui-theme="liquid-glass"]`.
- **Q1 (Save Semantics):** Follow Color Theme's exact live-preview + Save/Reset flow (`useSavable` + `uiThemePreview` in `useTheme()`, persists to `localStorage['modrinth-ui-theme']` on Save, reverts cleanly on Reset/unmount).
- **Q2 (Selector Control Style):** 2 visual `.preview-radio` cards (`Default` | `Liquid Glass`) in a dedicated **Theme** section directly below the **Color Theme** section in Appearance Settings.
- **Q3 (Optical Recipe & Lensing):**
  - Subtle theme-adaptive ambient mesh backdrop on `.app-grid-layout` / `.app-contents` (background-image only, never `backdrop-filter`).
  - Clear thick optical glass (`blur(18px–24px) saturate(185%–205%)`), multi-layered specular `inset box-shadow` rims, subtle dynamic radial specular sheen (`::after` or layered gradients, never flat `1px solid` borders alone), and fluid elastic motion (`cubic-bezier(0.22, 1, 0.36, 1)`).
  - Conservative SVG `<feDisplacementMap>` edge lensing (`#lg-edge-lens`) mounted conditionally via `apps/app-frontend/src/app/shell/liquid-glass-filters.vue` on decorative non-text focal rim layers only (modals / floating bars), auto-disabled when `advancedRendering` is off or `prefers-reduced-motion: reduce`, and guarded so WebKit/Chromium never loses CSS `backdrop-filter` or blurs text.
- **Q4 (Color Theme Matrix):** Tuned optical tokens and WCAG AA contrast across all 4 resolved color modes: `.dark-mode`, `.light-mode`, `.oled-mode`, and `.retro-mode`.
- **Q5 (Branch):** Working directly in current checkout on branch `ui-liquid-glass` (no separate worktree).
- **Q6 (`packages/ui` Footprint):** Strictly a 1-line `<slot name="after-color-theme" />` in `packages/ui/src/layouts/shared/appearance-settings/layout.vue`; all Liquid Glass styles, components, state, and FormatJS strings live inside `apps/app-frontend`.

---

## 2. Monorepo Mapping & Critical Technical Constraints

- **Appearance Settings:**
  - Desktop host: `apps/app-frontend/src/features/settings/display/appearance-settings.vue`
  - Shared layout: `packages/ui/src/layouts/shared/appearance-settings/layout.vue`
  - Website host (untouched): `apps/frontend/src/pages/settings/index.vue`
- **Theme State & CSS Tokens:**
  - Singleton composable (no Pinia in `apps/app-frontend`): `apps/app-frontend/src/composables/use-theme.ts`
  - Color tokens: `packages/assets/styles/variables.scss`, `packages/tooling-config/tailwind/tailwind-preset.ts`
  - App global entry stylesheet: `apps/app-frontend/src/assets/stylesheets/global.scss`
- **Bootstrap & Tauri CSP:**
  - Entry HTML: `apps/app-frontend/index.html`
  - `apps/app/tauri.conf.json` enforces `script-src: "... 'self'"` **without** `'unsafe-inline'`.
  - Therefore FOUC prevention uses an external same-origin classic script `apps/app-frontend/public/theme-boot.js` loaded in `<head>` before `global.scss`.
- **Stacking Context, Pseudo-Element & Media Guardrails:**
  - NEVER apply `backdrop-filter` or `transform` to `.app-grid-layout`, `.app-contents`, or `.app-viewport` (traps `position: fixed` descendants).
  - NEVER apply `backdrop-filter` or opacity overrides to `<img>`, `<svg>`, `.avatar`, or `.ad-parent` (native Tauri ad WebView slot in `apps/app-frontend/src/app/shell/sidebar/promotion.vue`).
  - NEVER clobber existing `::before` pseudo-elements: `.app-sidebar::before` (left inset drop shadow), `.nav-button::before` (active circle animation), `.button-frame--colored::before` (top edge sheen), `.app-contents::before` (`fixed z-30` viewport frame).
  - Preserve existing z-index ladder (`NewModal` 119–121+, `FloatingPanel` 9995, `ButtonMenuPanel`/`ContextMenu`/`MultiSelect` 9999–10000, `WindowControls` 10001, `FloatingMenu` 100000, `Combobox` 100005, `Tooltip` 100010).
  - Preserve WAAPI and Vue transition properties (`scale`, `transform`, `height`) on `.modal-body`, `.floating-expand-*`, `.tooltip-*`, `.floating-action-bar-*`, `QuickInstanceSwitcher`, and `@dnd-kit` drag cards.
  - `.disable-advanced-rendering` (`App.vue` toggle when `advancedRendering` is false) disables `backdrop-filter` and SVG filters cleanly with readable high-contrast fallback fills.

---

## 3. Execution Phases & File Ownership

### Phase 2 — Optical Prototype (Completed / Iterated Before Full Rollout)
- Create `apps/app-frontend/src/assets/stylesheets/liquid-glass-prototype.scss` (scoped under `html[data-ui-theme='liquid-glass']`) covering:
  - 4-mode token definitions (`dark-mode`, `light-mode`, `oled-mode`, `retro-mode`)
  - Shell canvas ambient mesh + `.app-contents::before` glass rim
  - `.app-sidebar` + `::after` specular sheen (preserving `::before` & `.ad-parent`)
  - `.app-title-bar`, `.app-grid-navbar`, window controls capsule
  - Settings Modal (`.modal-body`, `TabbedModal` sidebar/content panes, selected tab pill)
  - `.disable-advanced-rendering` and `prefers-reduced-motion` fallbacks
- Temporarily import in `apps/app-frontend/src/assets/stylesheets/global.scss` and verify `pnpm --filter @modrinth/app-frontend build`.

### Phase 3 — Parallel Sub-Agent Execution

#### Wave 1 (Disjoint Parallel Agents)
- **Agent 1 (Settings & Boot State):**
  - Create `apps/app-frontend/public/theme-boot.js`
  - Modify `apps/app-frontend/index.html` (`data-ui-theme="default"` + `<script src="/theme-boot.js"></script>`)
  - Modify `apps/app-frontend/src/composables/use-theme.ts` (`UI_THEME_OPTIONS`, `UiTheme`, `uiThemePreferred`, `uiThemePreview`, `uiThemeActive`, `localStorage['modrinth-ui-theme']`, `[data-ui-theme]` watcher + `prepareThemeColorTransition()`)
  - Modify `packages/ui/src/layouts/shared/appearance-settings/layout.vue` (1-line `<slot name="after-color-theme" />` only)
  - Create `apps/app-frontend/src/features/settings/display/ui-theme-selector.vue` (2 `.preview-radio` cards with FormatJS messages & `activeColorMode` + miniature Liquid Glass preview)
  - Modify `apps/app-frontend/src/features/settings/display/appearance-settings.vue` (`useSavable` + `uiThemePreview` + `#after-color-theme` slot)
  - Run `pnpm --filter @modrinth/app-frontend intl:extract` (updates `apps/app-frontend/src/locales/en-US/index.json`)
- **Agent 2 (Liquid Glass Theme Layer):**
  - Create `apps/app-frontend/src/app/shell/liquid-glass-filters.vue` (conditional SVG `<defs>` with `#lg-edge-lens` displacement map)
  - Modify `apps/app-frontend/src/App.vue` (import & conditionally mount `<LiquidGlassFilters v-if="appTheme.uiThemeActive === 'liquid-glass' && appTheme.advancedRendering" />`)
  - Create `apps/app-frontend/src/assets/stylesheets/liquid-glass.scss` covering all 4 color modes, shell canvas/frame, titlebar, window controls, nav rail, sidebar, instance cards (`Instance.vue`, `instance-card-view.vue`, `instance-card.vue`), cards, modals (`NewModal`, `TabbedModal`), `FloatingActionBar` (`UnsavedChangesPopup`), buttons (`ButtonFrame`, `.btn`), toggles, segmented controls, `.preview-radio`, inputs, `DropdownSelect`, menus/popovers/comboboxes/tooltips, notifications, media/ad guards, `.disable-advanced-rendering`, and `prefers-reduced-motion`.
  - Delete `apps/app-frontend/src/assets/stylesheets/liquid-glass-prototype.scss` and import `./liquid-glass.scss` in `apps/app-frontend/src/assets/stylesheets/global.scss`.

#### Wave 2 (Visual & Animation Guard)
- **Agent 3 (Visual & Animation Guard):**
  - Audit zero Default-theme leakage (`html[data-ui-theme='default']`)
  - Audit stacking context & z-index ladder across modals, dropdowns, comboboxes, context menus, floating menus, tooltips, window controls
  - Audit media (`<img>`, `<svg>`, `Avatar`, instance icons, `.ad-parent`)
  - Audit pseudo-elements (`::before` preservation) & Vue/WAAPI/`@dnd-kit` animations
  - Audit Light/Dark/OLED/Retro WCAG AA contrast & `.disable-advanced-rendering` fallback
  - Patch any findings directly.

### Phase 4 — Debug, Verify & Review
- `pnpm --filter @modrinth/app-frontend build` (`vue-tsc --noEmit && vite build`) + verify `dist/theme-boot.js`
- `pnpm prepr:frontend:app` (lint + typecheck + i18n check)
- Verify `git diff --name-only` touches zero `apps/frontend` or `packages/app-lib` files and only 1 line in `packages/ui`
- `ponytail-audit` + `code-review` pass over the full diff
- Final `.gemini/LIQUID_GLASS_HANDOFF.md` update + `wip(liquid-glass)` commit.

---

## 4. Review Focus (Failure Modes Pinned)
1. Corrupt or blocked `localStorage` on startup → strict allowlist (`default` | `liquid-glass`) in `try/catch` in `theme-boot.js` and `use-theme.ts`.
2. Tauri CSP blocking boot script → external `'self'` `/theme-boot.js` verified present in `dist/theme-boot.js` and referenced in `dist/index.html`.
3. `backdrop-filter` trapping `position: fixed` or clipping overlays → zero `backdrop-filter`/`transform` on `.app-grid-layout`, `.app-contents`, `.app-viewport`; z-index ladder intact.
4. Media, ad WebView slot, or `::before` corruption → explicit guards on `img`, `svg`, `.avatar`, `.ad-parent`, `.app-sidebar::before`, `.nav-button::before`, `.button-frame--colored::before`.
5. Software rendering (`advancedRendering = false`) or `prefers-reduced-motion: reduce` → opaque-glass legible fallback and disabled elastic transitions.
