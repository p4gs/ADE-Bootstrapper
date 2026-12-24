//! What the app does when its controls are pressed, driven through the real view.

use crate::app::{EngineCmd, LocalState};
use crate::data::{ProjectReport, ProjectSummary, Shared};
use crate::testkit::{edit, healthy, make_missing, one_gap, three_gaps, Ui};
use ade_core::gui::insights::{Insight, InsightAction};
use ade_core::gui::inventory::{get_group, LifecycleAction, CAPABILITIES, CAPABILITY_GROUPS};
use ade_core::gui::jobs::{Job, JobStatus};
use ade_core::gui::verdict::AttentionRank;
use ade_core::report::StatusRow;
use std::collections::HashSet;

/// Tall enough that no control is scrolled out of reach.
const TALL: (f32, f32) = (1000.0, 2000.0);
const DIR: &str = "/Users/owner/code/example-repo";

fn ui(shared: Shared) -> Ui {
    Ui::new(shared, TALL, true)
}

fn start(id: &str, action: LifecycleAction) -> EngineCmd {
    EngineCmd::StartAction {
        id: id.to_string(),
        action,
    }
}

// ───────────────────────── shell ─────────────────────────

#[test]
fn overview_presses_reach_the_engine_as_commands() {
    let mut ui = ui(one_gap("overview"));
    ui.click("Install nono");
    ui.click("Open Secret Scanning");
    assert_eq!(
        ui.sent(),
        [
            start("nono", LifecycleAction::Install),
            EngineCmd::SetScope("secret-scanning".into())
        ]
    );
}

#[test]
fn choosing_a_scope_is_a_command_not_a_mutation() {
    let mut ui = ui(one_gap("overview"));
    ui.click("Projects");
    assert_eq!(ui.sent(), [EngineCmd::SetScope("projects".into())]);
    assert_eq!(ui.rt.state.snapshot.scope, "overview");
}

#[test]
fn cold_start_routes_the_overview_to_its_checking_state() {
    let cold = |scope: &str| {
        ui(Shared {
            have_first_detection: false,
            detecting: true,
            scope: scope.into(),
            ..Shared::default()
        })
    };
    let overview = cold("overview");
    assert!(overview.has("Checking your environment…"));
    assert!(!overview.has("Scanning capabilities…"));
    assert!(cold("secret-scanning").has("Scanning capabilities…"));
}

#[test]
fn the_toolbar_buttons_ask_for_a_refresh_and_an_update_check() {
    let mut ui = ui(healthy("overview"));
    for retired in ["Tab Capabilities", "Tab Projects", "Group by capability"] {
        assert!(!ui.has(retired), "{retired}");
    }
    ui.click("Refresh state");
    ui.click("Check for updates");
    assert_eq!(ui.sent(), [EngineCmd::Refresh, EngineCmd::CheckUpdates]);
}

#[test]
fn a_toast_can_be_dismissed() {
    let mut ui = ui(Shared {
        toast: Some("Up to date".into()),
        ..healthy("overview")
    });
    assert!(ui.has("Up to date"));
    ui.click("Dismiss notice");
    assert_eq!(ui.sent(), [EngineCmd::DismissToast]);
}

/// The content slides over the sidebar, as in a native split view, and the covered rows leave the
/// accessibility tree with it.
#[test]
fn the_sidebar_closes_over_several_frames_and_leaves_the_tree() {
    let mut ui = ui(one_gap("overview"));
    let left = |ui: &Ui| {
        ui.rt
            .elements()
            .iter()
            .find(|e| e.key.as_deref() == Some("page"))
            .map(|e| e.rect[0])
    };
    let named = |ui: &Ui| format!("{:?}", ui.rt.accessibility_json()).contains("\"Activity\"");
    let rest = left(&ui).expect("page");
    assert!(rest > 200.0 && named(&ui));
    ui.rt.click("Toggle sidebar");
    for _ in 0..3 {
        ui.rt.frame(1.0 / 60.0);
    }
    let mid = left(&ui).expect("page");
    assert!(mid > 1.0 && mid < rest - 1.0, "at {mid}, rest {rest}");
    ui.settle();
    assert_eq!(left(&ui), Some(0.0));
    assert!(!named(&ui));
}

#[test]
fn every_control_is_named_for_assistive_technology() {
    for scope in ["overview", "projects", "activity", "secret-scanning"] {
        let ui = ui(one_gap(scope));
        for e in ui.shown().iter().filter(|e| e.role == "button") {
            assert!(
                e.accessible_name
                    .as_deref()
                    .is_some_and(|name| !name.is_empty()),
                "{scope}: {}",
                e.path
            );
        }
        let tree = format!("{:?}", ui.rt.accessibility_json());
        assert!(
            tree.contains("Secret Scanning") && tree.contains("Refresh state"),
            "{scope}"
        );
    }
}

// ───────────────────────── dialogs ─────────────────────────

#[test]
fn uninstall_goes_through_the_coverage_consequence_dialog() {
    let mut ui = ui(one_gap("secret-scanning"));
    assert!(!ui.has("Confirm uninstall trufflehog"));
    ui.click("Uninstall provider");
    assert!(ui.has("Confirm uninstall trufflehog") && ui.has("Cancel uninstall trufflehog"));
    assert!(
        ui.sent().is_empty(),
        "nothing is asked of the engine before the confirmation"
    );
    ui.click("Confirm uninstall trufflehog");
    assert_eq!(ui.sent(), [start("trufflehog", LifecycleAction::Uninstall)]);
    assert!(!ui.has("Confirm uninstall trufflehog"));
}

#[test]
fn cancelling_or_escaping_the_confirm_dialog_changes_nothing() {
    let mut ui = ui(one_gap("secret-scanning"));
    ui.click("Uninstall provider");
    ui.click("Cancel uninstall trufflehog");
    assert!(!ui.has("Confirm uninstall trufflehog"));
    ui.click("Uninstall provider");
    ui.rt.key(rune::KeyEvent::from(rune::Key::Escape));
    ui.settle();
    assert!(!ui.has("Confirm uninstall trufflehog") && ui.has("Uninstall provider"));
    assert!(ui.sent().is_empty());
}

#[test]
fn the_bulk_preview_starts_exactly_the_selected_installs() {
    let mut shared = one_gap("overview");
    make_missing(&mut shared, &["gitleaks", "ocean"]);
    let mut ui = ui(shared);
    ui.click("Install all missing");
    assert!(
        ui.has("Select ocean"),
        "the manual candidate is shown, not silently left out"
    );
    ui.rt.try_click("Select ocean").ok();
    ui.click("Select gitleaks");
    ui.click("Confirm bulk install");
    assert_eq!(ui.sent(), [start("nono", LifecycleAction::Install)]);
    assert!(!ui.has("Confirm bulk install"));
}

#[test]
fn cancelling_the_bulk_preview_starts_nothing() {
    let mut shared = one_gap("overview");
    make_missing(&mut shared, &["gitleaks"]);
    let mut ui = ui(shared);
    ui.click("Install all missing");
    ui.click("Cancel bulk install");
    assert!(ui.sent().is_empty() && !ui.has("Confirm bulk install"));
}

// ───────────────────────── overview ─────────────────────────

const SANDBOX_GAP: &str = "Attention Execution Sandboxing has no provider installed.";

#[test]
fn an_attention_action_reports_the_verdicts_command() {
    let mut ui = ui(three_gaps());
    ui.click("Reinstall RTK");
    ui.click(SANDBOX_GAP);
    ui.click("Install nono");
    assert_eq!(
        ui.sent(),
        [
            start("rtk", LifecycleAction::Reinstall),
            start("nono", LifecycleAction::Install)
        ]
    );
}

#[test]
fn a_busy_attention_action_shows_working_instead_of_its_button() {
    let mut shared = three_gaps();
    shared.jobs = vec![job("job-1", "nono", JobStatus::Running)];
    let mut ui = ui(shared);
    assert!(ui.has("Reinstall RTK"), "busy is per capability");
    ui.click(SANDBOX_GAP);
    assert!(!ui.has("Install nono") && ui.has("working…"));
}

#[test]
fn a_manual_gap_offers_guidance_not_a_command() {
    let mut ui = ui(three_gaps());
    ui.click("Attention Semantic Code Search has no provider installed.");
    assert!(ui.rt.elements().iter().any(|e| e
        .text
        .as_deref()
        .is_some_and(|t| t.contains("Install from"))));
    assert!(!ui.has("Install CocoIndex") && !ui.has("To fix this, run:"));
    assert!(ui.sent().is_empty());
}

#[test]
fn install_all_missing_appears_only_from_two_gaps() {
    let mut shared = one_gap("overview");
    assert!(!ui(three_gaps()).has("Install all missing"));
    make_missing(&mut shared, &["gitleaks"]);
    assert!(ui(shared).has("Install all missing"));
}

#[test]
fn the_all_clear_counts_follow_what_is_enabled() {
    let caption = |disabled: usize| {
        format!(
            "{} capabilities across {} areas",
            CAPABILITIES.len() - disabled,
            CAPABILITY_GROUPS.len()
        )
    };
    let mut shared = healthy("overview");
    shared
        .capabilities
        .iter_mut()
        .find(|cap| cap.id == "gitleaks")
        .unwrap()
        .enabled = false;
    let mut ui = ui(shared);
    assert!(ui.has("Everything is covered.") && ui.has(&caption(1)));
    ui.rt.update(|m, _| m.snapshot = healthy("overview"));
    ui.settle();
    assert!(ui.has(&caption(0)));
}

#[test]
fn a_fresh_machine_is_welcomed_and_offered_the_bulk_flow() {
    for shared in [healthy("overview"), three_gaps()] {
        assert!(!ui(shared).has("Welcome to ADE."));
    }
    let mut shared = healthy("overview");
    let missing: Vec<&str> = CAPABILITIES
        .iter()
        .map(|def| def.id)
        .filter(|id| !["trufflehog", "claude-code"].contains(id))
        .collect();
    make_missing(&mut shared, &missing);
    let mut ui = ui(shared);
    assert!(ui.has("Welcome to ADE."));
    ui.click("Set up your environment");
    assert!(ui.has("Confirm bulk install"));
}

#[test]
fn export_report_is_offered_in_every_state() {
    for shared in [healthy("overview"), three_gaps()] {
        let mut ui = ui(shared);
        ui.click("Export posture report");
        assert_eq!(ui.sent(), [EngineCmd::ExportPosture]);
    }
}

// ───────────────────────── insights ─────────────────────────

fn insight(id: &str, headline: &str, group: &'static str) -> Insight {
    let name = get_group(group).expect("real group").name;
    Insight {
        id: id.to_string(),
        group_id: group,
        group_name: name,
        headline: headline.to_string(),
        evidence: "test fixture".to_string(),
        action: Some(InsightAction {
            label: format!("Open {name}"),
            group_id: group.to_string(),
        }),
        rank: AttentionRank::Insight,
    }
}

#[test]
fn insight_actions_report_the_real_group_and_the_real_id() {
    let insights = vec![insight(
        "osv-db-age",
        "The OSV database is 21 days old.",
        "dependency-scanning",
    )];
    let mut ui = ui(Shared {
        insights,
        ..healthy("overview")
    });
    ui.click("Insight osv-db-age: Open Dependency Scanning");
    ui.click("Dismiss insight osv-db-age");
    assert_eq!(
        ui.sent(),
        [
            EngineCmd::SetScope("dependency-scanning".into()),
            EngineCmd::DismissInsight("osv-db-age".into())
        ]
    );
}

#[test]
fn the_overview_shows_the_top_five_insights_and_never_a_dismissed_one() {
    let insights: Vec<Insight> = (0..7)
        .map(|n| {
            insight(
                &format!("f-{n}"),
                &format!("Fixture insight {n}."),
                "secret-scanning",
            )
        })
        .collect();
    let shown = ui(Shared {
        insights: insights.clone(),
        ..healthy("overview")
    });
    for n in 0..7 {
        assert_eq!(
            shown.has(&format!("Fixture insight {n}.")),
            n < 5,
            "insight {n}"
        );
    }
    let dismissed: HashSet<String> = insights.iter().map(|i| i.id.clone()).collect();
    assert!(shown.has("INSIGHTS"));
    assert!(!ui(Shared {
        insights,
        dismissed_insights: dismissed,
        ..healthy("overview")
    })
    .has("INSIGHTS"));
}

#[test]
fn a_groups_own_page_shows_its_insight_without_a_link_to_itself() {
    let insights = vec![insight(
        "cov",
        "2 of 5 projects have no Secret Scanning wired.",
        "secret-scanning",
    )];
    let mut ui = ui(Shared {
        insights,
        ..healthy("secret-scanning")
    });
    assert!(ui.has("2 of 5 projects have no Secret Scanning wired."));
    assert!(!ui.has("Insight cov: Open Secret Scanning"));
    ui.click("Dismiss insight cov");
    assert_eq!(ui.sent(), [EngineCmd::DismissInsight("cov".into())]);
}

// ───────────────────────── providers ─────────────────────────

#[test]
fn choosing_a_provider_drives_the_inspector() {
    let mut ui = ui(healthy("secret-scanning"));
    ui.click("Gitleaks");
    ui.click("Uninstall provider");
    assert!(ui.has("Confirm uninstall gitleaks"));
}

#[test]
fn the_filter_and_the_search_narrow_the_list() {
    let mut shared = healthy("secret-scanning");
    make_missing(&mut shared, &["gitleaks"]);
    let mut filtered = ui(shared.clone());
    filtered.click("Filter Installed");
    assert!(filtered.has("TruffleHog") && !filtered.has("Gitleaks"));
    let searched = Ui::with_local(
        shared,
        LocalState {
            query: edit("gitl"),
            ..LocalState::default()
        },
        TALL,
        true,
    );
    assert!(searched.has("Gitleaks"));
    assert!(searched.rt.find("TruffleHog").is_none());
}

// ───────────────────────── projects ─────────────────────────

fn with_project() -> Shared {
    let row = |id: &str, state: &str| StatusRow {
        id: id.to_string(),
        title: format!("{id} title"),
        enabled: state != "disabled",
        state: state.to_string(),
        findings: Vec::new(),
    };
    let project = ProjectSummary {
        id: "abc".to_string(),
        dir: DIR.to_string(),
        config_ok: true,
    };
    let mut shared = Shared {
        projects: vec![project],
        ..healthy("projects")
    };
    let modules = vec![row("secrets", "applied"), row("sandbox", "disabled")];
    shared.reports.insert(
        "abc".to_string(),
        ProjectReport {
            verify_ok: true,
            modules,
        },
    );
    shared
}

#[test]
fn remove_ade_is_armed_then_confirmed_never_direct() {
    let mut ui = ui(with_project());
    ui.click(&format!(
        "Withdraw ade's files and managed blocks from {DIR}"
    ));
    assert!(ui.sent().is_empty());
    ui.click(&format!("Withdraw ade from {DIR}"));
    assert_eq!(ui.sent(), [EngineCmd::RemoveAde("abc".into())]);
}

#[test]
fn registering_a_project_needs_a_path() {
    let mut empty = ui(with_project());
    empty.rt.try_click("Register project").ok();
    assert!(empty.sent().is_empty());
    let local = LocalState {
        project_input: edit(DIR),
        ..LocalState::default()
    };
    let mut filled = Ui::with_local(with_project(), local, TALL, true);
    filled.click("Register project");
    assert_eq!(filled.sent(), [EngineCmd::RegisterProject(DIR.into())]);
}

#[test]
fn a_matrix_cell_opens_its_column_group() {
    let mut ui = ui(with_project());
    ui.click(&format!("Open Secret Scanning for {DIR}"));
    assert_eq!(ui.sent(), [EngineCmd::SetScope("secret-scanning".into())]);
}

// ───────────────────────── activity ─────────────────────────

fn job(id: &str, capability: &str, status: JobStatus) -> Job {
    Job {
        id: id.to_string(),
        capability_id: capability.to_string(),
        action: "install".to_string(),
        status,
        // Over a day old, so its caption is a clock time and never drifts.
        started_at: "2026-01-15T09:30:00Z".to_string(),
        finished_at: (status != JobStatus::Running).then(|| "2026-01-15T09:31:00Z".to_string()),
        exit_code: match status {
            JobStatus::Ok => Some(0),
            JobStatus::Error => Some(1),
            JobStatus::Running => None,
        },
        log: vec![
            format!("$ brew install {capability}"),
            "==> Downloading".to_string(),
        ],
    }
}

#[test]
fn a_log_opens_in_place_and_states_only_facts_that_exist() {
    let jobs = vec![
        job("job-2", "trufflehog", JobStatus::Running),
        job("job-1", "nono", JobStatus::Error),
    ];
    let mut ui = ui(Shared {
        jobs,
        ..healthy("activity")
    });
    assert!(!ui.has("1 command · exit 1"));
    ui.click("Log job-1");
    ui.click("Log job-2");
    assert!(
        ui.has("1 command · exit 1"),
        "a finished job states its result"
    );
    assert!(!ui.has("1 command"), "a running one claims none");
    assert!(ui.sent().is_empty());
}

// ───────────────────────── the sweep can fail ─────────────────────────

mod invariant {
    use crate::app::{LocalState, Model};
    use crate::testkit::Ui;
    use rune::{col, el, row, text, Cx, El, Env, Runtime};

    fn violations(view: fn(&Model, &mut Cx<Model>) -> El) -> Vec<String> {
        let size = (200.0, 60.0);
        let model = Model::detached(Default::default(), LocalState::default());
        let mut ui = Ui {
            rt: Runtime::new(model, view, size, Env::new(true, 1.0)),
            size,
        };
        ui.settle();
        ui.violations()
    }

    #[test]
    fn it_catches_a_label_past_the_edge() {
        let found = violations(|_, _| row().child(text("x".repeat(400))));
        assert!(found.iter().any(|v| v.starts_with("OVERFLOW")), "{found:?}");
    }

    #[test]
    fn it_catches_text_drawn_over_text() {
        let found = violations(|_, _| {
            row()
                .child(text("first label"))
                .child(text("second label").ml(-30.0))
        });
        assert!(found.iter().any(|v| v.starts_with("OVERLAP")), "{found:?}");
    }

    #[test]
    fn it_catches_a_key_used_twice() {
        let found = violations(|_, _| {
            col()
                .child(el().key("a").h(4.0))
                .child(el().key("a").h(4.0))
        });
        assert!(
            found.iter().any(|v| v.starts_with("DUPLICATE KEY")),
            "{found:?}"
        );
    }
}

/// A mono font Rune has to load in the background leaves a covered window spinning (see
/// [`crate::app::families`]).
#[cfg(target_os = "macos")]
#[test]
fn the_monospaced_font_is_registered_before_the_window_opens() {
    let (sans, mono) = crate::app::families();
    assert_eq!(sans, crate::theme::FAMILIES.0);
    assert_eq!(mono, ".SF NS Mono");
}
