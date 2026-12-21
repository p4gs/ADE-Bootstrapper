# Control Center on Rune: comparison with egui

The port of the Control Center and the ADE Status tray app from egui to
[Rune](https://github.com/anomalyco/rune), pinned to `e3d4646fecabbf0f40554cc13dc5ba7749964a4d`.

**Decision (2026-12-20): Rune is the plan for this GUI.** The owner ran the Rune build and found that it
looks and feels much better and smoother than egui. The comparison first recommended staying on egui, on
size, build time and Rune's lack of releases. Those costs are unchanged and are listed below.

## Left before this is ready to merge

- [ ] Rune's covered-window CPU bug: report it upstream, then move the pin to a fixed commit. Until then the
      app works around the one known trigger.
- [ ] Measure CPU with the window in front after an accessibility read (ISC-346).
- [x] Update `serde` (1.0.230) and `serde_json` (1.0.157). `cargo deny` now passes advisories, bans,
      licences and sources.
- [x] Record the owner-reviewed approvals for `rune` and `rune-kit-core` in `.sscsb/policy/packages.toml`.
- [ ] Accept or reduce the larger binaries (51.1 MB and 24.6 MB) and slower builds (about 2.7x clean).
- [ ] Build and launch on Linux and Windows.
- [ ] Give insight buttons readable accessible names, and expose the stat tiles and coverage rows by name.
- [ ] Agree how the Rune pin gets reviewed and updated while it has no releases.

## Measurements

One Apple silicon Mac. egui was built with Rust 1.97.1, Rune with 1.99.1, both with the repo's release
profile.

| Measure | egui | Rune |
|---|---|---|
| Crates, Control Center (normal + build) | 188 | 69 |
| Crates, ADE Status | 41 | 62 |
| Packages in the lockfile | 448 | 99 |
| Control Center binary | 19.8 MB | 51.1 MB |
| ADE Status binary | 1.0 MB | 24.6 MB |
| Clean release build, both apps | 52.8 s | 2 min 24.7 s |
| Release rebuild after touching `overview.rs` | 19.5 / 17.6 s | 44.2 / 45.6 s |
| Rust source, both apps, tests included | 11,579 lines | 7,315 lines |
| Cold start to a visible window | not measured | about 0.6 s (3 runs) |

The egui cold start was not measured because that build takes focus when it launches. Times to a visible
window were read by polling about every 0.1 s.

The source count overstates the gain a little: the port keeps two screenshot sets as an on-demand test
instead of egui's 36 checked-in goldens and their harness.

## The September bake-off criteria

| Criterion | Result on Rune |
|---|---|
| 1. Owner's pick from light and dark screenshots | Met: the owner chose Rune after running the build |
| 2. Accessibility tree names rows and buttons | Met, and controls can be pressed by name |
| 3. Builds and launches on Linux and Windows | Not tested; only macOS was built |
| 4. Supply chain | Fewer crates, but a git dependency with no releases. Licences, bans and sources pass |
| 5. Retina text and scroll feel | Text is sharp in 2x captures; the owner finds the app smoother than egui. Scrolling was not judged separately |

## Accessibility and end-to-end driving

`interceptor macos` drove the app in the background without taking focus. It opened Activity and
Projects, then closed and reopened the sidebar, all by accessible name. The tray menu is readable the same
way. egui also exposed named, pressable controls, so this is parity rather than a gain.

Weak spots: insight buttons carry raw ids in their names, and the stat tiles and most coverage rows were
not seen as named items.

## What Rune replaced

- The Liquid Glass sidebar, toolbar, title bar and traffic-light placement: Rune's `SplitView`, `Chrome`
  and system materials. `src/chrome/` and `ade-core::gui::chrome` are gone.
- The menu-bar item and its menu: `rune::Tray`.
- The bundled Inter files and the Lucide font: Rune's own fonts and icons.

## Gaps and workarounds

- **A covered window can use a full CPU core.** When Rune finishes loading a font in the background while
  the window is fully covered, it asks for a redraw that a covered window never performs, and asks again
  on every turn of the loop. Here the first monospaced text triggered it, after an accessibility read
  built the page in the background: 101-105% CPU until uncovered. The app now registers the system's
  monospaced font before the window opens, and stays at 0-2%. **The bug itself is still in Rune**: text
  that needs another fallback font, such as an emoji or Chinese characters in a project name, could
  trigger it again. It has not been reported upstream.
- **No releases.** The pin is a git commit, and updating means reviewing a moving branch.
- **A newer compiler.** Rune needs Rust 1.99.1, so `rust-toolchain.toml` now pins it for the whole
  workspace.
- **Feature unification.** Built together, the tray app inherits the Control Center's Rune features and
  nearly doubles in size, so `scripts/bundle-apps.sh` builds it on its own.
- **Approvals skip the registry check.** `sscsb deps approve` checks names against crates.io, and Rune
  comes from GitHub, so the owner-reviewed approvals were recorded with `--offline`.

## Screenshots

Rendered offscreen by the app's own views with test data:
`SHOTS=<dir> cargo test -p ade-control-center shots -- --ignored`.

| egui | Rune |
|---|---|
| ![egui overview, dark](rune/egui_overview_dark.png) | ![Rune overview, dark](rune/overview_dark.png) |
| ![egui overview, light](rune/egui_overview_light.png) | ![Rune overview, light](rune/overview_light.png) |

The egui images are its test goldens, taken at a smaller window size and 1x scale.

| More Rune screens | |
|---|---|
| ![Rune capability page, dark](rune/group_dark.png) | ![Rune projects, light](rune/projects_light.png) |
| ![Rune activity, dark](rune/activity_dark.png) | ![Rune bulk install, light](rune/bulk_light.png) |
