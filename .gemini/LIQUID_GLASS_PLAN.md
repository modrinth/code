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

---

## 5. Phase 5 — True Optical Liquid Glass Redesign & Right Sidebar Overlap Fix

### 5.1 Real-App Audit & Root-Cause Analysis (`apple-design` Improvement Mode)

#### Finding 1 (Layout Overlap Bug — Fix First): Right Sidebar "Join Discord server" / "Tham gia máy chủ Discord" Collides with "Upgrade to Modrinth+" / "Nâng cấp lên Modrinth+"
- **Exact Root Cause:**
  - `apps/app-frontend/src/app/shell/sidebar/promotion.vue:58-66` renders `<a ref="upgradeLink">` with `class="absolute bottom-[250px] w-full ... z-10"` instead of placing it in the `.app-sidebar` flex column.
  - Because `upgradeLink` is removed from normal flex flow, the scroll wrapper in `apps/app-frontend/src/app/shell/sidebar/index.vue:97-143` extends all the way down to `bottom: 250px`, directly **behind** `upgradeLink`. Upstream's `promotionPaddingStyle` (`paddingBottom: calc(1rem + upgradeHeight)`) only adds clearance at the extreme bottom of the scroll list; at `scrollTop = 0` or mid-scroll on tall sidebars (such as `apps/app-frontend/src/pages/project/Index.vue:3-54` teleporting `ProjectSidebarCompatibility`, `ProjectSidebarLinks`, `ProjectSidebarTags`, `ProjectSidebarCreators`, `ProjectSidebarDetails`), whichever link falls in the `bottom: 250px–298px` band renders directly behind the transparent "Upgrade to Modrinth+" text.
  - In Phase 4, `apps/app-frontend/src/assets/stylesheets/liquid-glass.scss:661` also set `--brand-gradient-fade-out-color: transparent`, erasing `.sidebar-scroll-fade` (`h-8`, 32px) and making the collision 100% opaque.
- **Rust Ads Window Geometry Safety (`apps/app/src/api/ads.rs:379-396`):**
  - `get_webview_position` pins the native Tauri ad overlay strictly to the bottom-right `300×250` logical px (`x = outer_width - 300*dpr`, `y = outer_height - 250*dpr`).
  - Changing `<a ref="upgradeLink">` in `promotion.vue` from `absolute bottom-[250px]` to a normal `relative shrink-0 sidebar-upgrade-link` flex child placed directly above `.ad-parent` (`shrink-0`, `min-h-[250px] max-h-[250px]`) keeps `.ad-parent` at the **exact same bottom-right 300×250 coordinates** while shrinking `.app-sidebar-scrollable` (`min-h-0 grow shrink`) so scrolled links physically clip **above** the promo bar at every scroll position and window height (fixing the overlap cleanly in both Default and Liquid Glass themes without changing Default's typography, colors, or ad placement).

#### Finding 2 (Flat / Muddy Frosted Surfaces): Unmatched Modern `packages/ui` Surface Classes & Heavy Opacity
Phase 4 targeted `.card-shadow.bg-bg-raised.rounded-xl`, `[data-library-instance-card]`, and `.card`, missing the modern Tailwind Surface System (`bg-surface-1.5`, `bg-surface-2`, `bg-surface-2.5`, `bg-surface-3`, `bg-surface-4`, `border-surface-4/5`) used across the app, while also using murky `0.44–0.78` dark fills, heavy `blur(20px–24px)`, and a `0.36` viewport veil (`--lg-content-canvas-bg`):

| Reported Area | Exact Component & DOM Selectors Verified in Repo |
| --- | --- |
| **Version Table** | `packages/ui/src/components/project/ProjectPageVersions.vue` → `packages/ui/src/components/base/Table.vue` (`div.overflow-hidden.rounded-2xl.border-surface-4:has(> div > table)`, `thead > tr.bg-surface-3`, `tbody > tr.bg-surface-2` / `bg-surface-1.5`), `VersionFilterControl.vue` (`MultiSelect` filter triggers), `TagItem.vue`, `Pagination.vue` |
| **Files Table** | `packages/ui/src/layouts/shared/files-tab/layout.vue` → `FileUploadDragAndDrop` (`rounded-[20px] border-surface-4`), `FileTableHeader.vue` (`sticky top-0 z-10 bg-surface-3`), `FileTableRow.vue` (`li[data-file-path]` with `bg-surface-2` / `bg-surface-1.5` / `bg-surface-2.5`), `FileNavbar.vue` |
| **Instance Content & Modpack Card** | `packages/ui/src/layouts/shared/content-tab/layout.vue` → `ManagedContentCard` (`section.rounded-[20px].border-surface-4` with `.bg-surface-3` body & `.bg-surface-2` footer), `ContentCardTable.vue` (`div[role="table"].rounded-[20px]` with sticky `.bg-surface-3` header & `[data-content-card-item]` rows), `FilterPills.vue` (`.filter-pills__chips`) |
| **Skin Cards & Demo Bar** | `packages/ui/src/components/skin/SkinButton.vue` (`.skin-button`, `background: var(--surface-3); border-radius: 20px`), `SkinLikeTextButton.vue` (dashed dropzone card), `apps/app-frontend/src/pages/Skins.vue:1269-1296` (sticky bottom demo account floating banner `rounded-[20px] border-surface-5 bg-surface-3`) |
| **Tab Pills (`Nội dung / Tệp / Thế giới`, `Mô tả / Phiên bản`)** | `packages/ui/src/components/base/NavTabs.vue` (`nav.rounded-full.bg-bg-raised.p-1` + sliding indicator `div.pointer-events-none.absolute.rounded-full.bg-button-bgSelected` / `bg-button-bg`) — missed because Phase 4 only targeted `.rounded-xl` |
| **Modpack / Project Cards** | `packages/ui/src/components/project/card/ProjectCard.vue` (`.project-card-container > div.border-surface-4.bg-surface-3.rounded-2xl`) |
| **Refraction Pipeline** | `apps/app-frontend/src/app/shell/liquid-glass-filters.vue` previously applied `feTurbulence` via `filter:` only on 1.5px `::after` borders — zero live `backdrop-filter: url(#...)` optical bezel refraction. |

---

### 5.2 Apple HIG Liquid Glass Two-Layer Architecture & Optical Physics

1. **Two-Layer Material Discipline (`liquid-glass.md`, `materials.md`, `lists-and-tables.md`, `tab-bars.md`, `toolbars.md`, `buttons.md`, `color.md`):**
   - **Ambient Viewport Canvas (`.app-grid-layout`, `.app-contents`):** Let the subtle multi-stop ambient mesh shine through a near-transparent content well (`--lg-content-canvas-bg: transparent` in Dark/OLED/Retro, `rgba(255, 255, 255, 0.14)` in Light) instead of burying it under a `0.36` dark veil, so scrolled content visibly peeks and refracts behind floating glass controls.
   - **Layer 1 — True Optical Liquid Glass (Navigation, Floating Chrome, Sticky Bars, Controls):**
     - Crisp low-to-medium blur (`blur(8px–10px) saturate(200%)` for floating pills/tabs/buttons/bars; `blur(14px–16px) saturate(195%–205%)` for structural chrome, sticky headers, modals, popovers) + clear low-opacity glass tint + multi-layered specular rims + subtle cool/warm chromatic edge bounce.
     - **Color budget (`color.md › Liquid Glass color`, `buttons.md › Style`):** Keep glass chrome, inactive tabs, secondary buttons, and filter pills neutral/monochrome; reserve brand green tint strictly for 1–2 primary actions and active selection indicators per view.
   - **Layer 2 — Refined Layered Glass-Tinted Content Materials (Tables, Cards, Skins):**
     - Follow Apple HIG's rule against stacking heavy `backdrop-filter` glass-on-glass across dense scrolling content (`liquid-glass.md`: "Liquid Glass belongs in the navigation layer; content uses standard materials").
     - Style `Table.vue` rows, `FileTableRow`, `ContentCardItem`, `ProjectCard`, `SkinButton`, and `[data-library-instance-card]` with airy layered translucent fills, crisp specular top hairlines, alternating row contrast, luminous hover sheen, and spring transitions (`cubic-bezier(0.22, 1, 0.36, 1)`), keeping **zero** per-row `backdrop-filter` so massive modpacks, version lists, and virtualized skin grids scroll at a locked 60fps.

2. **Physics-Based SVG `<feDisplacementMap>` Bezel Refraction (WebView2 / Chromium-Native):**
   - **Optics Math (`archisvaze/liquid-glass` / `kube.io` convex-squircle bezel):**
     - New tiny pure-TS generator `apps/app-frontend/src/app/shell/liquid-glass-displacement.ts` renders two theme-independent displacement PNG data URIs once at mount on an offscreen `<canvas>` (`data:image/png;base64,...`, already permitted by `apps/app/tauri.conf.json` `img-src: ... data:`):
       - **Pill map (`160×48`, 16% bezel width):** matched to horizontal pills/capsules (`NavTabs`, floating action bars, Skins demo floating bar, topbar status capsule).
       - **Panel map (`192×128`, 9% bezel width):** matched to floating modals, popovers, dropdown menus, sticky table headers, and toasts.
     - Interior pixels encode exact sRGB neutral `rgb(128, 128, 0)` (zero displacement → razor-sharp text in the center). Bezel pixels sample a convex squircle surface profile $h(d) = (1 - (1 - d)^4)^{1/4}$, apply Snell's Law refraction ($n_1 = 1.0 \to n_2 = 1.5$), and encode normalized outward refraction vector $(\Delta x, \Delta y)$ into the Red ($X$) and Green ($Y$) channels.
   - **SVG Filter Graph (`apps/app-frontend/src/app/shell/liquid-glass-filters.vue`):**
     - Declares `#lg-refract-pill` and `#lg-refract-panel` with mandatory **`color-interpolation-filters="sRGB"`** (prevents linearRGB mid-gray drift!).
     - Pipeline: `<feGaussianBlur stdDeviation="3.5|6.5">` → `<feImage x="0%" y="0%" width="100%" height="100%" preserveAspectRatio="none">` → 3-channel RGB `<feDisplacementMap>` with subtle chromatic scale spread (pill: R=`13`, G=`11.5`, B=`10`; panel: R=`16`, G=`14`, B=`12`) isolated via `<feColorMatrix>` and recombined via exact `<feComposite operator="arithmetic" k1="0" k2="1" k3="1" k4="0">` (zero alpha inflation) → `<feColorMatrix type="saturate" values="1.95">`.
   - **Engine & Accessibility Guard (`data-lg-refraction="on"` on `<html>`):**
     - Enabled **only** when `uiThemeActive === 'liquid-glass'`, `advancedRendering === true`, Chromium/WebView2 engine is active (`/Chrome\/|Edg\//.test(navigator.userAgent)` — avoids WebKit Bug #245510 blank-backdrop on macOS WKWebView/Linux WebKitGTK and Firefox), and none of `prefers-reduced-transparency: reduce`, `prefers-contrast: more`, or `prefers-reduced-motion: reduce` match.
     - Non-Chromium engines and fallback states seamlessly render pure-CSS `blur(...) saturate(...)` or opaque high-contrast fallbacks.

3. **Compact Optical Token & WCAG AA/AAA Contrast Matrix (All 4 Color Modes):**

| Mode | Canvas Base | Clear Glass Pill / Panel Composite | Primary Text (Ratio) | Default Text (Ratio) | Secondary Text (Ratio) | Active Brand Accent (Ratio) |
| --- | --- | --- | --- | --- | --- | --- |
| **Dark** | `#0b0f17` + subtle ambient mesh | `rgba(22, 27, 38, 0.34)` + top sheen (~`#1f2633`) | `#ffffff` (15.2:1) | `#dde5ef` (11.9:1) | `#b4c0cf` (8.1:1; 6.1:1 over brightest hotspot) | `#1bd96a` (8.5:1) |
| **Light** | `#e9eff7` + luminous mesh | `rgba(255, 255, 255, 0.62)` (~`#f5f8fc`) | `#0f172a` (16.7:1) | `#1e293b` (13.6:1) | `#475569` (6.9:1) | `#0a7141` on `#d8f3e5` (4.94:1 AA) |
| **OLED** | `#010204` + faint prism mesh | `rgba(10, 12, 18, 0.48)` (~`#11151d`) | `#ffffff` (18.3:1) | `#e0e7f0` (14.2:1) | `#b8c4d2` (10.1:1) | `#1bd96a` (10.3:1) |
| **Retro** | `#131611` + warm sage mesh | `rgba(28, 31, 25, 0.42)` (~`#242820`) | `#f4f1e4` (13.4:1) | `#d8d9c9` (10.4:1) | `#b6b9ae` (7.6:1) | `#3cdb36` (8.2:1) |

4. **Accessibility & Fallback Matrix (`accessibility.md`, `liquid-glass.md › Tauri and Electron`):**
   - `[data-advanced-rendering='false']` / `.disable-advanced-rendering`: disables all `backdrop-filter` and SVG filters, applies crisp opaque `--lg-fallback-*` surfaces.
   - `@media (prefers-reduced-transparency: reduce)`: removes transparency/refraction, promotes to opaque fallback surfaces.
   - `@media (prefers-contrast: more)`: removes SVG refraction, raises border opacity (`0.36`/`0.58`) and surface contrast to ≥ 7:1.
   - `@media (prefers-reduced-motion: reduce)`: disables spring transitions and SVG displacement.

---

### 5.3 Phase 5 Checkpointed Execution Steps (Pending `[GATE 1]` Approval)

- **Step 5.1 — Fix Right Sidebar Overlap Bug (`promotion.vue` + `sidebar/index.vue`):**
  - Move `<a ref="upgradeLink">` in `apps/app-frontend/src/app/shell/sidebar/promotion.vue` from `absolute bottom-[250px] z-10` into normal flex flow (`relative shrink-0 sidebar-upgrade-link`) directly above `.ad-parent` (`shrink-0`).
  - Update `apps/app-frontend/src/app/shell/sidebar/index.vue` so the scroll container clips cleanly above `Promotion` (keeping subtle `pb-4` breathing room when `showAd` is true and preserving `.sidebar-scroll-fade`).
  - Verify zero change to `.ad-parent` 300×250 bottom-right coordinates, zero regression in Default theme.
  - Checkpoint: update `.gemini/LIQUID_GLASS_HANDOFF.md` + `wip(liquid-glass)` commit.
- **Step 5.2 — Physics-Based SVG `<feDisplacementMap>` Bezel Refraction Pipeline:**
  - Create `apps/app-frontend/src/app/shell/liquid-glass-displacement.ts` (convex-squircle Snell's Law canvas map generator + `supportsBackdropUrlDisplacement()` Chromium detector).
  - Rewrite `apps/app-frontend/src/app/shell/liquid-glass-filters.vue` with `#lg-refract-pill` and `#lg-refract-panel` (`sRGB`, 3-channel RGB chromatic bezel split, exact arithmetic recombination) and reactive `html[data-lg-refraction='on']` lifecycle management (respecting `prefers-reduced-transparency`, `prefers-contrast`, `prefers-reduced-motion`).
  - Add single non-visual semantic hook class `skin-demo-floating-bar` to the sticky demo banner wrapper in `apps/app-frontend/src/pages/Skins.vue:1271` (zero Default impact).
  - Preserve all `apps/app/src/main.rs` and `apps/app-frontend/src/App.vue` window visibility fixes untouched.
  - Checkpoint: update `.gemini/LIQUID_GLASS_HANDOFF.md` + `wip(liquid-glass)` commit.
- **Step 5.3 — Optical Liquid Glass Stylesheet Redesign (`liquid-glass.scss`):**
  - Redesign `apps/app-frontend/src/assets/stylesheets/liquid-glass.scss` (100% scoped under `html[data-ui-theme='liquid-glass']`; zero edits to `packages/ui` or `apps/frontend`):
    - Clearer 4-mode optical glass tokens + WCAG AA/AAA contrast guarantees + chromatic specular rims.
    - `html[data-ui-theme='liquid-glass'][data-lg-refraction='on']` live WebView2 `backdrop-filter: url(#lg-refract-pill)` / `url(#lg-refract-panel)` upgrades on floating pills, `NavTabs`, floating action bars, Skins demo banner, topbar status pill, modals, popovers/context menus/dropdowns, sticky table headers, and toasts.
    - Full coverage for all previously flat surfaces: `NavTabs` capsule & sliding pill, `Table.vue` (Version table), `Files` tab (`FileUploadDragAndDrop`, `FileTableHeader`, `FileTableRow`, `FileNavbar`), `Instance Content` (`ManagedContentCard`, `ContentCardTable`, `ContentCardItem`, `FilterPills`), `Skins` (`.skin-button`, `SkinLikeTextButton`, `.skin-demo-floating-bar`), `ProjectCard` (Browse/Discover modpack cards), `TagItem`, `VersionFilterControl`, `Pagination`, right sidebar scroll fade + `.sidebar-upgrade-link` glass strip, and buttons/inputs/toggles.
    - Complete fallback layer for `[data-advanced-rendering='false']`, `prefers-reduced-transparency: reduce`, `prefers-contrast: more`, and `prefers-reduced-motion: reduce`.
  - Checkpoint: update `.gemini/LIQUID_GLASS_HANDOFF.md` + `wip(liquid-glass)` commit.
- **Step 5.4 — Verification, Quality Audit & Final Handoff:**
  - Run `npx --yes pnpm@12.11.2 prepr:frontend:app` (0 errors).
  - Run `npx --yes pnpm@12.11.2 turbo run build --filter=@modrinth/app-frontend` (clean build + `dist/theme-boot.js` present).
  - Compile `liquid-glass.scss` with Sass and assert 0 unscoped top-level selectors.
  - Inspect `git diff --stat` (zero `apps/frontend`, zero `packages/ui` beyond existing 1-line slot, zero `apps/app` Rust regressions).
  - Run `ponytail-review` + `code-review` pass, update `.gemini/LIQUID_GLASS_HANDOFF.md`, and create final `wip(liquid-glass)` commit.
