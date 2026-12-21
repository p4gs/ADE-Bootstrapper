//! Shared test scaffolding: fixtures, a driver over Rune's headless runtime, and the offscreen
//! renderer behind the pixel snapshots.
//!
//! The driver runs the real [`view`](crate::app::view) and real handlers. It has no engine, so
//! every command a control asks for lands in [`Model::sent`] instead.

use crate::app::{view, EngineCmd, LocalState, Model};
use crate::data::Shared;
use ade_core::gui::inventory::{get_capability, CapabilityStatus, CAPABILITIES};
use rune::{ElementInfo, Env, Runtime, TextEdit};

pub struct Ui {
    pub rt: Runtime<Model>,
    pub size: (f32, f32),
}

impl Ui {
    pub fn new(shared: Shared, size: (f32, f32), dark: bool) -> Ui {
        Ui::with_local(shared, LocalState::default(), size, dark)
    }

    pub fn with_local(shared: Shared, local: LocalState, size: (f32, f32), dark: bool) -> Ui {
        let mut ui = Ui {
            rt: Runtime::new(
                Model::detached(shared, local),
                view,
                size,
                Env::new(dark, 1.0),
            ),
            size,
        };
        ui.settle();
        ui
    }

    /// Steps past every animation.
    pub fn settle(&mut self) {
        for _ in 0..90 {
            self.rt.frame(1.0 / 60.0);
        }
    }

    /// What is on screen: laid out, inside the window, and not fading out.
    pub fn shown(&self) -> Vec<ElementInfo> {
        let (w, h) = self.size;
        let visible = |e: &ElementInfo| {
            let [x, y, ew, eh] = e.rect;
            !e.exiting
                && e.layer_opacity > 0.01
                && ew > 0.0
                && eh > 0.0
                && x < w
                && x + ew > 0.0
                && y < h
                && y + eh > 0.0
        };
        self.rt.elements().into_iter().filter(visible).collect()
    }

    /// Whether anything is in the tree under this name or text, on screen or scrolled out of it.
    pub fn has(&self, name: &str) -> bool {
        self.rt.elements().iter().any(|e| {
            !e.exiting
                && (e.accessible_name.as_deref() == Some(name) || e.text.as_deref() == Some(name))
        })
    }

    /// Presses a control by its accessible name, which is also its key.
    pub fn click(&mut self, name: &str) {
        self.rt.click(name);
        self.settle();
    }

    pub fn sent(&self) -> &[EngineCmd] {
        &self.rt.state.sent
    }

    /// Text cut off at the window's right edge, text drawn over other text, and duplicate keys.
    pub fn violations(&mut self) -> Vec<String> {
        let mut out: Vec<String> = self
            .rt
            .take_duplicate_keys()
            .into_iter()
            .map(|key| format!("DUPLICATE KEY {key:?}"))
            .collect();
        let shown = self.shown();
        for e in &shown {
            let [x, _, w, _] = visible_rect(e, &shown);
            if w > 0.0 && x + w > self.size.0 + 0.5 {
                out.push(format!(
                    "OVERFLOW {} {:?} ends at {:.0}",
                    e.path,
                    name_of(e),
                    x + w
                ));
            }
        }
        let texts: Vec<(&str, [f32; 4])> = shown
            .iter()
            .filter(|e| e.text.is_some())
            .map(|e| (name_of(e), visible_rect(e, &shown)))
            .collect();
        for (i, (a, ra)) in texts.iter().enumerate() {
            for (b, rb) in &texts[i + 1..] {
                let [_, _, w, h] = intersect(*ra, *rb);
                if w > 1.0 && h > 2.0 {
                    out.push(format!("OVERLAP {a:?} x {b:?} by {w:.0}x{h:.0}"));
                }
            }
        }
        out
    }
}

fn name_of(e: &ElementInfo) -> &str {
    e.text
        .as_deref()
        .or(e.accessible_name.as_deref())
        .unwrap_or("")
}

fn intersect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (x, y) = (a[0].max(b[0]), a[1].max(b[1]));
    let (right, bottom) = (
        (a[0] + a[2]).min(b[0] + b[2]),
        (a[1] + a[3]).min(b[1] + b[3]),
    );
    [x, y, (right - x).max(0.0), (bottom - y).max(0.0)]
}

/// The part of an element left after every clipping or scrolling ancestor has cut it.
fn visible_rect(e: &ElementInfo, all: &[ElementInfo]) -> [f32; 4] {
    all.iter()
        .filter(|a| a.clips || a.scroll_axes != [false, false])
        .filter(|a| {
            e.path
                .strip_prefix(a.path.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .fold(e.rect, |rect, a| intersect(rect, a.rect))
}

pub fn edit(text: &str) -> TextEdit {
    let mut edit = TextEdit::default();
    edit.text = text.to_string();
    edit
}

/// A healthy, installed row for a real capability id, so taxonomy lookups resolve.
pub fn cap(id: &str) -> CapabilityStatus {
    let def = get_capability(id).expect("real capability id");
    CapabilityStatus {
        id: def.id.to_string(),
        name: def.name.to_string(),
        kind: def.kind,
        capability: def.capability.to_string(),
        description: def.description.to_string(),
        method: def.method,
        pkg: def.pkg.map(String::from),
        guidance: def.guidance.map(String::from),
        installed: true,
        path: Some(format!("/opt/homebrew/bin/{id}")),
        version: Some("3.96.0".to_string()),
        reports_version: !def.version_args.is_empty(),
        inactive: None,
        running: None,
        enabled: true,
        latest_version: None,
        update_available: false,
        issues: Vec::new(),
    }
}

/// Every capability installed and healthy, with detection finished. `last_detection_at` stays
/// `None` so the freshness caption never drifts between two runs.
pub fn healthy(scope: &str) -> Shared {
    Shared {
        capabilities: CAPABILITIES.iter().map(|def| cap(def.id)).collect(),
        have_first_detection: true,
        scope: scope.to_string(),
        ..Shared::default()
    }
}

/// [`healthy`] with the sandbox provider missing.
pub fn one_gap(scope: &str) -> Shared {
    let mut shared = healthy(scope);
    make_missing(&mut shared, &["nono"]);
    shared
}

pub fn make_missing(shared: &mut Shared, ids: &[&str]) {
    for id in ids {
        let gone = shared
            .capabilities
            .iter_mut()
            .find(|cap| cap.id == *id)
            .expect("real capability id");
        gone.installed = false;
        gone.version = None;
    }
}

/// One broken tool (rtk), one gap ADE can fill (nono) and one only the owner can (semantic
/// search): the attention list's three action shapes side by side.
pub fn three_gaps() -> Shared {
    let mut shared = one_gap("overview");
    let broken = shared
        .capabilities
        .iter_mut()
        .find(|cap| cap.id == "rtk")
        .expect("rtk");
    broken.version = None;
    broken.issues.push(ade_core::types::Finding::error(
        "RTK is on PATH but its version probe failed",
    ));
    // Every provider, not just the manual ones: a single healthy one covers the group.
    make_missing(&mut shared, &["cocoindex", "ccc", "serena"]);
    shared
}
