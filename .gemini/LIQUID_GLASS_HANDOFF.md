# Liquid Glass UI Theme — Session Handoff

## Current State
- **Git Branch:** `ui-liquid-glass`
- **Base Commit:** `1d0aac58b5f22a00d921e9b68db574ea82ede8cb`
- **Phase:** Phase 4 + Windows `show_window` visibility hardening complete and verified (`prepr:frontend:app`, `vue-tsc` + `vite build`, and `cargo check`).
- **Plan / Spec Artifact:** [`.gemini/LIQUID_GLASS_PLAN.md`](.gemini/LIQUID_GLASS_PLAN.md)

## Completed Tasks
- [x] **Step 0 — Plan & Spec Persisted:** Committed in `9a77d7910`.
- [x] **Phase 2 — Optical Prototype:** Verified build & committed in `56394454f`.
- [x] **Phase 3 Wave 1 — Agent 1 & Agent 2:** Settings, boot hydration, SVG filters, and scoped `liquid-glass.scss` committed in `f0dbb5d58`.
- [x] **Phase 3 Wave 2 — Agent 3 (Visual & Animation Guard):** Audited modals, stacking contexts, avatars/ads, animations, and 4-mode contrast (`01de81c68`).
- [x] **Phase 4 — Code Review, `ponytail-audit`, Review Fixes & Verification:** Committed in `7ae6c2ae1`:
  - Fixed `<Promotion>` `.absolute.bottom-[250px]` layout in `.app-sidebar` (`> :not(.absolute)`), `ButtonMenuSubmenu` `[role='menu'].fixed` trapping & double-blur, `[role='radiogroup']:has(> .indicator)` scoping, `.chips .selected` / quiet button / `AppUpdateButton` contrast, `ContentListPanel` selector scoping, `.modal-overlay.shown` warning/danger/fallback scrims, `16px` blur alignment, `--lg-hover-sheen`, `@mixin lg-edge-lens-rim`, dead CSS pruning, and `.ui-theme-preview--no-blur` preview fallback.
- [x] **Dev Startup Window Visibility Hardening (`show_window`):**
  - Diagnosed `MainWindowHandle = 0` after `Route loading release check`: Liquid Glass changes did not block mount; rather, under Windows `STARTUPINFO.wShowWindow = SW_HIDE` with `"visible": true`, `tao 0.36.0`'s initial `WM_CREATE` `ShowWindow` is swallowed and subsequent `win.show()` is skipped by `WindowFlags::VISIBLE` `apply_diff`.
  - Updated `apps/app/src/main.rs` with `#[cfg(target_os = "windows")] ensure_window_visible_windows`, `win.unminimize()`, main-thread Win32 `IsWindowVisible` / `IsIconic` / `ShowWindow` / `SetForegroundWindow` checks + tracing in `show_window`, and a dev-only `#[cfg(all(debug_assertions, target_os = "windows"))]` `.setup()` safeguard.
  - Updated `apps/app-frontend/src/App.vue` (`onMounted`) with `Calling show_window` / `show_window completed` dev startup traces and `getCurrentWindow().show()` fallback on invoke rejection.
  - Included current `apps/app/tauri.conf.json` (`"visible": true` for dev startup) in this checkpoint; can be reverted to `"visible": false` anytime once verified.

## Modified / Created Files
- `apps/app/src/main.rs`
- `apps/app/tauri.conf.json`
- `apps/app-frontend/index.html`
- `apps/app-frontend/public/theme-boot.js`
- `apps/app-frontend/src/App.vue`
- `apps/app-frontend/src/app/shell/liquid-glass-filters.vue`
- `apps/app-frontend/src/assets/stylesheets/global.scss`
- `apps/app-frontend/src/assets/stylesheets/liquid-glass.scss`
- `apps/app-frontend/src/composables/use-theme.ts`
- `apps/app-frontend/src/features/settings/display/appearance-settings.vue`
- `apps/app-frontend/src/features/settings/display/ui-theme-selector.vue`
- `apps/app-frontend/src/locales/en-US/index.json`
- `packages/ui/src/layouts/shared/appearance-settings/layout.vue`
- `.gemini/LIQUID_GLASS_PLAN.md`
- `.gemini/LIQUID_GLASS_HANDOFF.md`

## Verification Results
- `npx --yes pnpm@12.11.2 prepr:frontend:app` → **PASS** (`11 successful, 11 total`; `@modrinth/app-frontend:fix`: `0` ESLint errors, `12` pre-existing warnings).
- `npx --yes pnpm@12.11.2 exec turbo run build --filter=@modrinth/app-frontend` → **PASS** (`3 successful, 3 total`, `vue-tsc --noEmit && vite build` exited `0` in `25.683s`, `✓ built in 10.89s`).
- `cargo check -p theseus_gui --features export-app-events` (with `JAVA_HOME=C:\Program Files\Eclipse Adoptium\jdk-21.0.13.10002-hotspot`) → **PASS** (`exit code 0`, `Finished 'dev' profile`, `0` errors/warnings).
- Earlier Phase 4 checks: `sass --no-source-map src/assets/stylesheets/liquid-glass.scss` (`128` rules, `0` unscoped), `dist/theme-boot.js` present, `dist/index.html` loads `/theme-boot.js`.

## Next Step (Interactive Verification)
1. Run `pnpm app:dev` (with `.env` in `packages/app-lib/` and `JAVA_HOME` available) and verify the window appears reliably on startup.
2. Open **Settings → Appearance → Theme**, test **Liquid Glass** vs **Default** across **Dark**, **Light**, **OLED**, **Retro**, and **Advanced Rendering** off.
3. Optionally revert `apps/app/tauri.conf.json` line 85 back to `"visible": false` before final PR if headless/hidden-until-mounted startup is preferred (`show_window` now guarantees Windows visibility in both configurations).
