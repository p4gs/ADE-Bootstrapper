//! The shell: window, state, the command seam between the view and the engine, and the frame that
//! composes sidebar, toolbar, page, footer and dialogs.
//!
//! The view is a pure function of [`Model`]. A control never touches the engine itself: it calls
//! [`Model::emit`], which is also what lets a test assert "clicking X asks for exactly Y".
//! Every actionable control carries a unique accessible name (ISC-187).

use crate::data::{lock_shared, Engine, Shared};
use crate::modals::{bulk_modal, confirm_modal};
use crate::overview::{overview, OverviewState};
use crate::theme::{self, Palette};
use crate::ui::{button, fixed, line, para, spinner};
use ade_core::gui::inventory::{get_group, LifecycleAction, CAPABILITY_GROUPS};
use ade_core::gui::jobs::JobStatus;
use ade_core::gui::state::{ade_home_from_env, SCOPE_ACTIVITY, SCOPE_PROJECTS};
use ade_core::gui::verdict::build_verdict;
use ade_core::gui::views::{sidebar_model, toolbar_model, ProviderFilter, SidebarFacts};
use rune::{
    col, row, App, AppSpec, Chrome, Cx, El, Env, KeyEvent, Runtime, Spring, SystemMaterial,
    TextEdit, Tx, Waker,
};
use rune_kit_core::shell::{PaneMotion, PaneState, SidebarToggle, SplitView};
use rune_kit_core::Kit;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const TITLE: &str = "ADE Control Center";
const WINDOW: (f32, f32) = (1100.0, 740.0);
const MIN_WINDOW: (f32, f32) = (860.0, 560.0);

/// State that belongs to this window and is never persisted.
#[derive(Default)]
pub struct LocalState {
    pub project_input: TextEdit,
    pub query: TextEdit,
    /// The destructive action awaiting the owner's confirmation.
    pub confirm: Option<(String, LifecycleAction)>,
    pub confirm_remove_ade: Option<String>,
    /// The bulk-install preview: `Some` while open, holding the checked ids.
    pub bulk_selected: Option<HashSet<String>>,
    pub expanded_jobs: HashSet<String>,
    pub gallery: Option<crate::gallery::GalleryState>,
    pub selected_provider: Option<String>,
    pub filter: ProviderFilter,
    pub console_hidden: bool,
    pub console_tab: Option<String>,
    pub console_menu: bool,
    pub selected_attention: Option<String>,
}

/// Everything the view can ask the engine to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineCmd {
    SetScope(String),
    CheckUpdates,
    Refresh,
    SetCapabilityEnabled {
        id: String,
        enabled: bool,
    },
    StartAction {
        id: String,
        action: LifecycleAction,
    },
    RegisterProject(String),
    UnregisterProject(String),
    RemoveAde(String),
    LoadReport(String),
    SetModuleEnabled {
        project_id: String,
        module_id: String,
        enabled: bool,
    },
    DismissToast,
    DismissInsight(String),
    ExportPosture,
}

pub struct Model {
    engine: Option<Arc<Engine>>,
    waker: Option<Waker>,
    /// Set by engine threads when shared state moved; cleared when the snapshot is retaken.
    stale: Arc<AtomicBool>,
    pub snapshot: Shared,
    pub local: LocalState,
    pub sidebar: PaneState,
    /// Commands a test run asked for, in order.
    #[cfg(test)]
    pub sent: Vec<EngineCmd>,
}

impl Model {
    /// A window over fixed state with no engine behind it.
    pub fn detached(snapshot: Shared, local: LocalState) -> Model {
        Model {
            engine: None,
            waker: None,
            stale: Arc::default(),
            snapshot,
            local,
            sidebar: PaneState::new(theme::SIDEBAR_WIDTH).range(200.0, 320.0),
            #[cfg(test)]
            sent: Vec::new(),
        }
    }

    fn live() -> Model {
        let engine = Engine::new(ade_home_from_env());
        let snapshot = lock_shared(&engine.shared).clone();
        Model {
            engine: Some(engine),
            ..Model::detached(snapshot, LocalState::default())
        }
    }

    /// What an engine thread calls when it changed shared state.
    fn repaint(&self) -> impl Fn() + Send + 'static {
        let (stale, waker) = (Arc::clone(&self.stale), self.waker.clone());
        move || {
            stale.store(true, Ordering::Release);
            if let Some(waker) = &waker {
                waker();
            }
        }
    }

    /// The capabilities with a job in flight.
    pub fn busy(&self) -> HashSet<&str> {
        let running = self
            .snapshot
            .jobs
            .iter()
            .filter(|job| job.status == JobStatus::Running);
        running.map(|job| job.capability_id.as_str()).collect()
    }

    pub fn emit(&mut self, cmd: EngineCmd) {
        #[cfg(test)]
        self.sent.push(cmd.clone());
        let Some(engine) = self.engine.clone() else {
            return;
        };
        match cmd {
            EngineCmd::SetScope(scope) => engine.set_scope(&scope),
            EngineCmd::CheckUpdates => engine.check_updates(self.repaint()),
            EngineCmd::Refresh => engine.request_refresh(),
            EngineCmd::SetCapabilityEnabled { id, enabled } => {
                engine.set_capability_enabled(&id, enabled)
            }
            EngineCmd::StartAction { id, action } => engine.start_action(&id, action),
            EngineCmd::RegisterProject(dir) => engine.register_project(dir, self.repaint()),
            EngineCmd::UnregisterProject(id) => engine.unregister_project(id, self.repaint()),
            EngineCmd::RemoveAde(id) => engine.remove_ade_from_project(id, self.repaint()),
            EngineCmd::LoadReport(id) => engine.load_report(id, self.repaint()),
            EngineCmd::SetModuleEnabled {
                project_id,
                module_id,
                enabled,
            } => engine.set_module_enabled(project_id, module_id, enabled, self.repaint()),
            EngineCmd::DismissToast => engine.dismiss_toast(),
            EngineCmd::DismissInsight(id) => engine.dismiss_insight(&id),
            EngineCmd::ExportPosture => engine.export_posture(self.repaint()),
        }
        self.snapshot = lock_shared(&engine.shared).clone();
    }
}

fn setup(m: &mut Model, waker: Waker) {
    m.waker = Some(waker);
    if let Some(engine) = &m.engine {
        engine.start_poll(m.repaint());
    }
}

fn poll(m: &mut Model, _now: f64, _tx: &mut Tx) -> bool {
    if !m.stale.swap(false, Ordering::AcqRel) {
        return false;
    }
    if let Some(engine) = &m.engine {
        m.snapshot = lock_shared(&engine.shared).clone();
    }
    true
}

/// Cmd+Shift+G swaps the window for the component gallery (ISC-308).
fn on_key(m: &mut Model, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    let toggles = ev.is_command('g') && ev.mods.shift;
    if toggles {
        m.local.gallery = match m.local.gallery {
            Some(_) => None,
            None => Some(Default::default()),
        };
    }
    toggles
}

pub fn spec() -> AppSpec<Model> {
    AppSpec {
        min_size: Some(MIN_WINDOW),
        families: theme::FAMILIES,
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new(TITLE, WINDOW, Model::live, view)
    }
}

/// The families to open with, the system's monospaced font already registered.
///
/// Rune otherwise loads that font in the background the first time monospaced text is laid out,
/// then asks for a redraw. At the pinned commit a fully covered window never takes that redraw, and
/// the event loop spins a whole core until it is uncovered. A font registered up front needs no
/// background load. Elsewhere than macOS the file is absent and Rune's own lookup stands.
pub fn families() -> (&'static str, &'static str) {
    let (sans, mono) = theme::FAMILIES;
    let registered = std::fs::read("/System/Library/Fonts/SFNSMono.ttf")
        .ok()
        .and_then(|bytes| {
            let blank = |_: &(), _: &mut Cx<()>| col();
            Runtime::new((), blank, (1.0, 1.0), Env::new(false, 1.0))
                .add_font(bytes)
                .into_iter()
                .next()
        });
    // Called once, at launch, so the leaked name is one short string.
    (sans, registered.map_or(mono, |name| name.leak()))
}

pub fn application() -> App<Model> {
    // Lets the system sidebar material show behind the one pane that paints no fill.
    let mut window = rune::WindowOptions::default();
    window.transparent = true;
    App::new(AppSpec {
        families: families(),
        ..spec()
    })
    .app_id("com.ade-bootstrapper.control-center")
    // The content runs the full window height and the traffic lights float over the sidebar.
    .chrome(Chrome {
        full_size_content: true,
        traffic_lights: Some((16.0, 17.0)),
        drag_regions: true,
    })
    .window_options(window)
    .standard_menus()
}

pub fn view(m: &Model, cx: &mut Cx<Model>) -> El {
    let p = theme::palette(cx.system_dark());
    let k = theme::kit(&p);
    cx.foreground(p.text);
    cx.focus_ring(3.0, 1.5, p.accent.alpha(0.35));
    if let Some(gallery) = &m.local.gallery {
        return crate::gallery::gallery(&p, &k, gallery);
    }

    let s = &m.snapshot;
    let verdict = build_verdict(&s.capabilities);
    let running = s
        .jobs
        .iter()
        .filter(|job| job.status == JobStatus::Running)
        .count();
    let facts = SidebarFacts {
        scope: s.scope.clone(),
        running_jobs: running,
        project_count: s.projects.len(),
        freshness: s.last_detection_at.map(|at| at.elapsed()),
        detecting: s.detecting || s.checking_updates,
    };
    let sidebar = sidebar_model(&CAPABILITY_GROUPS, &verdict, &s.capabilities, &facts);
    let title = toolbar_model(&s.scope, &CAPABILITY_GROUPS, &verdict);

    let mut layer = Vec::new();
    let main = col()
        .key("page")
        .role("main")
        .w_full()
        .h_full()
        .min_h(0.0)
        .children(notices(&p, m))
        .child(page(&p, &k, m, cx, &verdict, running, &mut layer));
    let shell = SplitView::new(main)
        .sidebar(
            &m.sidebar,
            |m: &mut Model| &mut m.sidebar,
            crate::sidebar::sidebar(&p, &sidebar),
        )
        .sidebar_toggle(SidebarToggle::new().labels("Toggle sidebar", "Toggle sidebar"))
        .sidebar_toggle_key("Toggle sidebar")
        .toolbar(crate::header::toolbar(&p, &k, m, &title))
        .toolbar_in_panel()
        .flat_main(true)
        .no_background()
        .titlebar_inset(cx.titlebar_inset())
        .pane_motion(PaneMotion::new().spring(Spring::new(theme::DURATION_SIDEBAR, 0.0)))
        .reduced_motion(cx.is_reduced_motion())
        .build(&k);

    let s = &m.snapshot;
    if let Some((id, action)) = &m.local.confirm {
        confirm_modal(&p, &k, &s.capabilities, id, *action, &mut layer);
    }
    if let Some(selected) = &m.local.bulk_selected {
        bulk_modal(&p, &k, &s.capabilities, selected, &mut layer);
    }
    let body = col()
        .w_full()
        .h_full()
        .fill(p.panel)
        .system_material(SystemMaterial::Sidebar)
        .child(col().w_full().grow(1.0).min_h(0.0).child(shell))
        .child(footer(&p, &sidebar.footer));
    rune_kit_core::root(body, layer)
}

fn footer(p: &Palette, caption: &str) -> El {
    row()
        .w_full()
        .h(theme::FOOTER_HEIGHT)
        .items_center()
        .justify_center()
        .fill(p.panel)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.hairline)
        .child(fixed(caption, theme::regular(theme::SIZE_CAPTION), p.muted).key("freshness"))
}

/// The dismissible notice and the persistent state warning, above whatever page is open.
fn notices(p: &Palette, m: &Model) -> Vec<El> {
    let toast = m.snapshot.toast.as_ref().map(|toast| {
        row()
            .key("toast")
            .role("status")
            .gap(theme::S8)
            .px(theme::S12)
            .py(theme::S8)
            .mx(theme::S16)
            .mb(theme::S8)
            .items_center()
            .radius(theme::RADIUS_CONTROL)
            .fill(p.info.alpha(0.12))
            .child(para(toast, theme::regular(theme::SIZE_BODY), p.text).grow(1.0))
            .child(button(
                p,
                "Dismiss",
                "Dismiss notice",
                None,
                true,
                |m, _| m.emit(EngineCmd::DismissToast),
            ))
    });
    let warning = m.snapshot.state_warning.as_ref().map(|warning| {
        para(warning, theme::regular(theme::SIZE_CAPTION), p.warn)
            .key("state-warning")
            .px(theme::S16)
            .pb(theme::S6)
    });
    toast.into_iter().chain(warning).collect()
}

fn page(
    p: &Palette,
    k: &Kit,
    m: &Model,
    cx: &mut Cx<Model>,
    verdict: &ade_core::gui::verdict::HealthVerdict,
    running: usize,
    layer: &mut Vec<El>,
) -> El {
    let s = &m.snapshot;
    let group = get_group(&s.scope);
    let projects = s.scope == SCOPE_PROJECTS;
    let activity = s.scope == SCOPE_ACTIVITY;
    // The overview has its own checking state, so the landing page is never a blocking screen.
    if !s.have_first_detection && (projects || activity || group.is_some()) {
        return scanning(p, k);
    }
    if let Some(group) = group {
        return crate::group_page::group_page(p, k, m, page_size(m, cx), group, verdict, layer);
    }
    let body = if projects {
        crate::projects::projects_view(p, k, m)
    } else if activity {
        crate::activity::activity_view(p, k, &s.jobs, &m.local.expanded_jobs)
    } else {
        let width = (page_size(m, cx).0 - 2.0 * theme::S16).min(theme::CONTENT_MAX_WIDTH);
        overview(p, k, width, &OverviewState::of(m, verdict, running))
    };
    scroll_page(&s.scope, body)
}

/// The room right of the sidebar and between the toolbar and the footer.
fn page_size(m: &Model, cx: &Cx<Model>) -> (f32, f32) {
    let sidebar = if m.sidebar.is_open() {
        m.sidebar.width()
    } else {
        0.0
    };
    let (width, height) = cx.window_size();
    (
        (width - sidebar).max(0.0),
        (height - 48.0 - theme::FOOTER_HEIGHT).max(0.0),
    )
}

/// The page's scroll area, keyed by scope so each page keeps its own position.
fn scroll_page(scope: &str, body: El) -> El {
    col()
        .key(format!("scroll-{scope}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .child(col().w_full().px(theme::S16).py(theme::S16).child(body))
}

/// Cold start (ISC-191): a loading state, never a blank window.
fn scanning(p: &Palette, k: &Kit) -> El {
    col()
        .w_full()
        .pt(120.0)
        .gap(theme::S8)
        .items_center()
        .child(spinner(k, 28.0, p.muted))
        .child(line(
            "Scanning capabilities…",
            theme::regular(theme::SIZE_SECTION),
            p.text,
        ))
        .child(line(
            "Detecting installed tools and harnesses on this machine",
            theme::regular(theme::SIZE_CAPTION),
            p.muted,
        ))
}

/// Adds the key, or removes it if it was there.
pub fn toggle_key(set: &mut HashSet<String>, key: String) {
    if !set.remove(&key) {
        set.insert(key);
    }
}
