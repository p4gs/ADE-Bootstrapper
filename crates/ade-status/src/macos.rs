//! ADE Status — macOS menu-bar helper (Rust, no server: links ade-core).
//!
//! The status item, its menu and the app around it are Rune's (`rune::Tray` on a windowless
//! accessory `rune::App`). Rune hands tray updates to the main thread itself, so the polling
//! thread repaints the tray directly.
//!
//! Verification gotcha (macOS 26 "Tahoe"): third-party status items are
//! hosted as replica windows OWNED BY Control Center's process — a
//! CGWindowList probe filtered to THIS pid finds nothing even for a
//! working item. To verify materialization, diff layer-25 window IDs
//! across launch/kill.
//!
//! A background thread runs core capability detection on a timeout budget
//! shorter than its poll interval (the menu bar can never hang — ISC-189)
//! and reads running-job counts from `$ADE_HOME/jobs.json` (written by the
//! Control Center — ISC-171). Detection failure degrades the menu; it never
//! crashes (ISC-190).

use std::panic::AssertUnwindSafe;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ade_core::exec::{real_exec, real_which};
use ade_core::gui::inventory::{detect_capabilities, DetectOptions};
use ade_core::gui::jobs::{read_jobs_summary, read_last_finished};
use ade_core::gui::menubar::{build_menubar_payload, tray_title, MenubarPayload};
use ade_core::gui::state::{ade_home_from_env, load_gui_state};
use ade_core::types::{ExecFn, WhichFn};
use rune::{App, AppSpec, Shortcut, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

const POLL_SECS: u64 = 10;
const PROBE_TIMEOUT_SECS: u64 = 4;
const MAX_CAPABILITY_ROWS: usize = 20;
const CONTROL_CENTER_BUNDLE: &str = "com.ade-bootstrapper.control-center";

// ---------------------------------------------------------------------------
// Data layer (background thread).
// ---------------------------------------------------------------------------

/// One detection pass, with the live subprocess/PATH implementations.
fn poll_once() -> Result<MenubarPayload, String> {
    poll_once_with(real_exec(), real_which())
}

/// The detection pass, with `exec`/`which` injectable (ISC-190: this is what
/// lets a test simulate "detection itself fails" — a panic anywhere inside
/// `detect_capabilities`, which is exactly what a probe thread panicking
/// (`ade_core::gui::inventory::detect_capabilities`'s
/// `handle.join().expect("detect thread")`) looks like from here — WITHOUT
/// needing a real broken tool on the machine running the test).
///
/// `catch_unwind` is the tray's whole ISC-190 contract in one call: whatever
/// goes wrong inside detection becomes `Err(..)`, never a propagated panic —
/// so the poll thread's `loop` (`spawn_poll_loop`) survives to poll again
/// next cycle, and the main-thread render path always has a `Result` to
/// match on, never a crash. `AssertUnwindSafe` is required only because
/// `exec`/`which` are trait-object closures now passed in as parameters
/// (`Arc<dyn Fn + Send + Sync>` is not provably `RefUnwindSafe` — the
/// compiler cannot see inside a trait object to know it holds no interior
/// mutability); the closure itself does no mutation across the unwind
/// boundary, so asserting unwind-safety here is sound.
fn poll_once_with(exec: ExecFn, which: WhichFn) -> Result<MenubarPayload, String> {
    std::panic::catch_unwind(AssertUnwindSafe(|| {
        let home = ade_home_from_env();
        let state = load_gui_state(&home).state;
        let last_jobs = read_last_finished(&home);
        let latest = std::collections::BTreeMap::new();
        let capabilities = detect_capabilities(&DetectOptions {
            exec,
            which,
            disabled: &state.disabled,
            last_jobs: &last_jobs,
            latest_versions: &latest,
            probe_running: true,
            probe_timeout: Duration::from_secs(PROBE_TIMEOUT_SECS),
        });
        let running_jobs = read_jobs_summary(&home)
            .map(|(running, _)| running)
            .unwrap_or(0) as u32;
        build_menubar_payload(&capabilities, running_jobs)
    }))
    .map_err(|_| "detection panicked".to_string())
}

/// The live tray. Empty only until `main` has created it.
type Slot = Arc<Mutex<Option<Tray>>>;

/// One detection pass, shown as soon as it is known. Never runs on the main thread.
fn poll_and_show(slot: &Slot) {
    let result = poll_once();
    // A poisoned lock only means another poll panicked while painting; the tray is still good.
    let guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(tray) = guard.as_ref() {
        show(tray, result.as_ref().ok());
    }
}

/// One immediate poll (menu "Refresh Now").
fn spawn_one_shot_poll(slot: Slot) {
    std::thread::spawn(move || poll_and_show(&slot));
}

/// The standing 10s poll loop.
fn spawn_poll_loop(slot: Slot) {
    std::thread::spawn(move || loop {
        poll_and_show(&slot);
        std::thread::sleep(Duration::from_secs(POLL_SECS));
    });
}

fn open_control_center() {
    let by_bundle = Command::new("open")
        .args(["-b", CONTROL_CENTER_BUNDLE])
        .output();
    let opened = by_bundle
        .map(|output| output.status.success())
        .unwrap_or(false);
    if !opened {
        let _ = Command::new("open")
            .args(["-a", "ADE Control Center"])
            .output();
    }
}

// ---------------------------------------------------------------------------
// The status icon.
// ---------------------------------------------------------------------------

/// The status button's canvas, in points.
const ICON_SIZE: u32 = 18;

/// Distance from `p` to the segment `a`–`b`.
fn segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// The template icon at `scale`: a rounded square holding a check, in black with an antialiased
/// alpha edge. Rune's tray takes pixels, not a drawing callback, so the strokes are distance fields.
fn icon_pixels(scale: u32) -> Vec<u8> {
    let side = ICON_SIZE * scale;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let at = |v: u32| (v as f32 + 0.5) / scale as f32;
            let p = (at(x), at(y));
            // A 13pt square centred on (9, 9), corner radius 3.5, stroked 1.5pt.
            let (qx, qy) = ((p.0 - 9.0).abs() - 3.0, (p.1 - 9.0).abs() - 3.0);
            let edge = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - 3.5;
            let frame = 0.75 - edge.abs();
            // The check dips, then rises, stroked 1.6pt with round ends.
            let (start, dip, end) = ((5.4, 8.7), (7.9, 11.1), (12.2, 6.4));
            let check = 0.8 - segment_distance(p, start, dip).min(segment_distance(p, dip, end));
            let cover = (frame.max(check) * scale as f32 + 0.5).clamp(0.0, 1.0);
            pixels.extend([0, 0, 0, (cover * 255.0).round() as u8]);
        }
    }
    pixels
}

/// Template images are tinted by the system, so the mark follows the menu bar's appearance.
fn status_icon() -> TrayIcon {
    TrayIcon::rgba(ICON_SIZE, ICON_SIZE, icon_pixels(1))
        .with_rgba(ICON_SIZE * 2, ICON_SIZE * 2, icon_pixels(2))
        .point_size(ICON_SIZE as f32, ICON_SIZE as f32)
        .template(true)
}

// ---------------------------------------------------------------------------
// The dropdown's content, decoupled from the tray (ISC-190).
// ---------------------------------------------------------------------------

fn counts_line(payload: &MenubarPayload) -> String {
    format!(
        "{} ok · {} warn · {} err · {} missing{}",
        payload.counts.ok,
        payload.counts.warnings,
        payload.counts.errors,
        payload.counts.missing,
        if payload.counts.running_jobs > 0 {
            format!(" · {} job(s) running", payload.counts.running_jobs)
        } else {
            String::new()
        }
    )
}

/// One row of the dropdown's content — plain data, which is what makes
/// ISC-190's degraded-menu contract provable with a plain `#[test]`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MenuEntry {
    /// A disabled informational row.
    Info(String),
    Separator,
    /// A clickable action row. There is no "disabled action" state in this
    /// menu — a degraded snapshot changes what is shown ABOVE these rows,
    /// never whether these three work.
    Action {
        title: &'static str,
        action: TrayAction,
        /// The key pressed with Command, shown at the row's trailing edge
        /// (ISC-309, menu-bar surface).
        key: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayAction {
    Refresh,
    OpenControlCenter,
    Quit,
}

impl TrayAction {
    fn id(self) -> &'static str {
        match self {
            Self::Refresh => "refresh",
            Self::OpenControlCenter => "open",
            Self::Quit => "quit",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        [Self::Refresh, Self::OpenControlCenter, Self::Quit]
            .into_iter()
            .find(|action| action.id() == id)
    }
}

/// The whole dropdown's content, computed from the latest poll result alone.
/// Pure: no tray, no I/O.
///
/// The three action rows are appended UNCONDITIONALLY, after the payload
/// section and regardless of whether `payload` is present — this IS the
/// entire ISC-190 contract: whatever detection did (succeeded, is still
/// running, or panicked), "Refresh Now" / "Open Control Center" / "Quit ADE
/// Status" keep working. `menu_always_carries_working_actions_even_when_...`
/// below pins exactly this.
fn menu_plan(payload: Option<&MenubarPayload>) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    match payload {
        Some(payload) => {
            entries.push(MenuEntry::Info(format!("ADE — {}", payload.label)));
            entries.push(MenuEntry::Info(counts_line(payload)));
            entries.push(MenuEntry::Separator);
            for item in payload.items.iter().take(MAX_CAPABILITY_ROWS) {
                // The glyph column is two characters wide ("ok" is the
                // longest), so labels align down the menu.
                entries.push(MenuEntry::Info(format!("{:<2} {}", item.glyph, item.label)));
            }
        }
        None => {
            entries.push(MenuEntry::Info("ADE — status unavailable".to_string()));
            entries.push(MenuEntry::Info(
                "Capability detection is not responding".to_string(),
            ));
        }
    }
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::Action {
        title: "Refresh Now",
        action: TrayAction::Refresh,
        key: "r",
    });
    entries.push(MenuEntry::Action {
        title: "Open Control Center",
        action: TrayAction::OpenControlCenter,
        key: "o",
    });
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::Action {
        title: "Quit ADE Status",
        action: TrayAction::Quit,
        key: "q",
    });
    entries
}

// ---------------------------------------------------------------------------
// The tray itself.
// ---------------------------------------------------------------------------

fn tray_items(plan: &[MenuEntry]) -> Vec<TrayItem> {
    plan.iter()
        .map(|entry| match entry {
            MenuEntry::Info(text) => TrayItem::action("info", text.as_str()).enabled(false),
            MenuEntry::Separator => TrayItem::Separator,
            MenuEntry::Action { title, action, key } => {
                let item = TrayItem::action(action.id(), *title);
                match format!("mod+{key}").parse::<Shortcut>() {
                    Ok(shortcut) => item.key_equivalent(shortcut),
                    Err(_) => item,
                }
            }
        })
        .collect()
}

/// The text beside the icon and the spoken label. Healthy is a bare icon,
/// needs-attention adds the count, broken adds "!", and a tray with no
/// payload at all states "?" — the label carries the full sentence.
fn face(payload: Option<&MenubarPayload>) -> (String, String) {
    match payload {
        Some(payload) => (tray_title(payload), format!("ADE — {}", payload.label)),
        None => ("?".to_string(), "ADE — status unavailable".to_string()),
    }
}

/// Repaint the status button and dropdown. Safe from any thread.
fn show(tray: &Tray, payload: Option<&MenubarPayload>) {
    let (title, label) = face(payload);
    tray.set_title(title);
    tray.set_accessibility_label(label);
    tray.set_menu(tray_items(&menu_plan(payload)));
}

pub fn main() {
    // The helper never opens a window; Rune still wants a view for the one it could open.
    let spec = AppSpec::new("ADE Status", (1.0, 1.0), || (), |_: &(), _| rune::el());
    let app = App::new(spec).windowless().accessory();

    let slot: Slot = Arc::default();
    let (handle, for_menu) = (app.handle(), Arc::clone(&slot));
    let on_event = move |event| {
        let TrayEvent::Menu(id) = event else { return };
        match TrayAction::from_id(&id) {
            Some(TrayAction::Refresh) => spawn_one_shot_poll(Arc::clone(&for_menu)),
            Some(TrayAction::OpenControlCenter) => {
                std::thread::spawn(open_control_center);
            }
            Some(TrayAction::Quit) => handle.quit(),
            None => {}
        }
    };
    let spec = TraySpec::new("com.ade-bootstrapper.status", "ADE Status", status_icon())
        .menu(tray_items(&menu_plan(None)))
        .menu_on_primary_click(true);
    match Tray::new(spec, on_event) {
        Ok(tray) => {
            show(&tray, None);
            *slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(tray);
        }
        Err(error) => {
            eprintln!("ade-status: the menu-bar item could not be created: {error}");
            std::process::exit(1);
        }
    }
    spawn_poll_loop(slot);
    app.run();
}

// ---------------------------------------------------------------------------
// ISC-190 — tray degradation: when detection itself fails, the menu still
// opens with a degraded notice and "Open Control Center"/"Quit" keep
// working; the tray never hangs and never crashes.
//
// Everything here is pure Rust (`menu_plan`, `poll_once_with`) — no tray and
// no main thread needed, so these run as ordinary `#[test]`s under
// plain `cargo test`, not just as a live/manual check.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use ade_core::types::{ExecOpts, ExecResult};
    use std::time::Instant;

    fn sample_payload() -> MenubarPayload {
        poll_once_with(
            std::sync::Arc::new(|_argv: &[String], _opts: &ExecOpts| {
                ExecResult::failure(127, "not installed")
            }),
            std::sync::Arc::new(|_name: &str| None),
        )
        .expect("a fully-missing but non-panicking probe set still completes")
    }

    fn action_sequence(entries: &[MenuEntry]) -> Vec<TrayAction> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                MenuEntry::Action { action, .. } => Some(*action),
                _ => None,
            })
            .collect()
    }

    /// The literal ISC-190 contract: when there is no payload at all (never
    /// polled, or the last poll failed), the menu still opens with a
    /// degraded notice AND its three actions are present and unconditional.
    #[test]
    fn menu_always_carries_working_actions_even_when_detection_failed() {
        let plan = menu_plan(None);
        assert!(
            plan.contains(&MenuEntry::Info("ADE — status unavailable".to_string())),
            "missing the degraded notice: {plan:?}"
        );
        assert!(
            plan.contains(&MenuEntry::Info(
                "Capability detection is not responding".to_string()
            )),
            "missing the degraded detail line: {plan:?}"
        );
        assert_eq!(
            action_sequence(&plan),
            vec![
                TrayAction::Refresh,
                TrayAction::OpenControlCenter,
                TrayAction::Quit,
            ],
            "Refresh Now / Open Control Center / Quit must all be present and in order even with no payload"
        );
    }

    /// The same three actions in the same order also survive a HEALTHY
    /// payload — a regression guard so nobody accidentally makes them
    /// conditional on `payload` while "fixing" the degraded case above.
    /// ISC-309 (menu-bar surface): the three action rows carry native
    /// Command key equivalents — Cmd-R refresh, Cmd-O open, Cmd-Q quit —
    /// in BOTH the healthy and the degraded plan, because the equivalents
    /// are part of the same unconditional action block ISC-190 pinned.
    #[test]
    fn action_rows_carry_native_key_equivalents() {
        let healthy = sample_payload();
        for plan in [menu_plan(None), menu_plan(Some(&healthy))] {
            let keys: Vec<&str> = plan
                .into_iter()
                .filter_map(|entry| match entry {
                    MenuEntry::Action { key, .. } => Some(key),
                    _ => None,
                })
                .collect();
            assert_eq!(keys, vec!["r", "o", "q"]);
        }
    }

    #[test]
    fn a_healthy_payload_carries_the_same_three_actions() {
        let payload = sample_payload();
        let plan = menu_plan(Some(&payload));
        assert_eq!(
            action_sequence(&plan),
            vec![
                TrayAction::Refresh,
                TrayAction::OpenControlCenter,
                TrayAction::Quit,
            ]
        );
    }

    /// Simulates detection itself failing via an injected failing (panicking)
    /// `which`: a `which` panic occurs directly inside one of
    /// `detect_capabilities`'s per-capability scoped threads (`which` is
    /// called synchronously inside `probe_one`, unlike `exec`, which is
    /// wrapped in `with_timeout`'s OWN spawned thread) — so it reproduces,
    /// byte-for-byte, the real failure path this app is built to survive:
    /// `ade_core::gui::inventory::detect_capabilities`'s
    /// `handle.join().expect("detect thread")` panicking on the CALLING
    /// thread, which is exactly the panic `poll_once`'s `catch_unwind` exists
    /// to catch. Proves the poll never propagates that panic — which is what
    /// lets `spawn_poll_loop`'s `loop` keep polling on the next cycle instead
    /// of silently dying, and what gives `render()` a `Result` to match on
    /// instead of crashing the process.
    #[test]
    fn poll_once_survives_a_panicking_probe_without_crashing() {
        let exec: ExecFn = std::sync::Arc::new(|_argv: &[String], _opts: &ExecOpts| {
            ExecResult::failure(127, "not installed")
        });
        let panicking_which: WhichFn =
            std::sync::Arc::new(|_name: &str| panic!("simulated dead detector"));
        let result = poll_once_with(exec, panicking_which);
        assert!(
            result.is_err(),
            "a panic inside detection must degrade to Err, never propagate"
        );
    }

    /// The "killall simulating a dead detector" case, automated: an `exec`
    /// that panics on every call simulates one specific tool's probe
    /// subprocess wrapper being dead. Unlike `which` above, `exec` calls are
    /// wrapped in `with_timeout`'s own spawned thread — when that thread
    /// panics, its `Sender` is dropped mid-unwind, so `recv_timeout` returns
    /// almost immediately (not after the full timeout) with the "probe timed
    /// out" fallback `ExecResult`, and `detect_capabilities` treats it as an
    /// ordinary failed probe for THAT ONE capability. The pass as a whole
    /// still completes and reports Ok — a single dead detector cannot take
    /// down the rest, and cannot hang the tray.
    #[test]
    fn poll_once_isolates_a_single_dead_probe_without_failing_the_whole_pass() {
        let panicking_exec: ExecFn = std::sync::Arc::new(|_argv: &[String], _opts: &ExecOpts| {
            panic!("simulated dead detector")
        });
        let which: WhichFn = std::sync::Arc::new(|_name: &str| None);
        let started = Instant::now();
        let result = poll_once_with(panicking_exec, which);
        assert!(
            result.is_ok(),
            "one dead probe subprocess must not fail the whole detection pass: {result:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "an immediately-panicking probe must resolve fast, not wait out the full probe timeout"
        );
    }

    /// The quantitative half of "never hangs": even when EVERY probe's
    /// subprocess wrapper hangs forever (never returns, never panics — a
    /// genuinely dead detector, not just a fast-failing one), the whole pass
    /// still completes, bounded by the per-probe timeout — not the number of
    /// capabilities, since `detect_capabilities` runs them in parallel. Real
    /// wall-clock, not a mock: this is `with_timeout`'s bound proven all the
    /// way through the tray's own `poll_once_with`, at the app's own
    /// `PROBE_TIMEOUT_SECS`.
    #[test]
    fn poll_once_is_bounded_even_when_every_probe_hangs_forever() {
        let hung_exec: ExecFn = std::sync::Arc::new(|_argv: &[String], _opts: &ExecOpts| {
            std::thread::sleep(Duration::from_secs(3600));
            unreachable!("the timeout must win this race")
        });
        let which: WhichFn = std::sync::Arc::new(|_name: &str| None);
        let started = Instant::now();
        let result = poll_once_with(hung_exec, which);
        assert!(
            result.is_ok(),
            "a bounded-timeout pass still completes: {result:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(PROBE_TIMEOUT_SECS * 2),
            "poll_once_with took {:?}, longer than 2x the probe timeout — the tray would hang",
            started.elapsed()
        );
    }

    /// The plan reaches Rune's menu whole: info rows disabled, actions enabled with their shortcut.
    #[test]
    fn tray_items_keep_the_plan() {
        let plan = menu_plan(None);
        let items = tray_items(&plan);
        assert_eq!(items.len(), plan.len());
        for (entry, item) in plan.iter().zip(&items) {
            match entry {
                MenuEntry::Info(text) => {
                    assert_eq!(
                        *item,
                        TrayItem::action("info", text.as_str()).enabled(false)
                    );
                }
                MenuEntry::Separator => assert_eq!(*item, TrayItem::Separator),
                MenuEntry::Action { action, key, .. } => {
                    assert_eq!(TrayAction::from_id(action.id()), Some(*action));
                    let shortcut: Shortcut = format!("mod+{key}").parse().expect("shortcut");
                    assert_eq!(item.key_equivalent_shortcut(), Some(&shortcut));
                }
            }
        }
        assert_eq!(TrayAction::from_id("info"), None);
    }

    #[test]
    fn the_title_and_label_state_an_unavailable_tray() {
        assert_eq!(
            face(None),
            ("?".to_string(), "ADE — status unavailable".to_string())
        );
        let payload = sample_payload();
        assert_eq!(
            face(Some(&payload)),
            (tray_title(&payload), format!("ADE — {}", payload.label))
        );
    }

    /// A template image is black ink with alpha: the frame and the check are drawn, the rest is clear.
    #[test]
    fn the_icon_is_a_framed_check_in_black_ink() {
        for scale in [1, 2] {
            let side = ICON_SIZE * scale;
            let pixels = icon_pixels(scale);
            assert_eq!(pixels.len() as u32, side * side * 4);
            assert!(pixels.chunks(4).all(|p| p[..3] == [0, 0, 0]));
            let alpha = |x: f32, y: f32| {
                let (px, py) = ((x * scale as f32) as u32, (y * scale as f32) as u32);
                pixels[((py * side + px) * 4 + 3) as usize]
            };
            assert_eq!(alpha(0.2, 0.2), 0, "outside");
            assert_eq!(alpha(5.0, 5.0), 0, "inside the frame, off the check");
            assert!(alpha(9.0, 2.6) > 120, "top edge");
            assert!(alpha(7.9, 11.0) > 120, "the check's corner");
        }
    }
}
