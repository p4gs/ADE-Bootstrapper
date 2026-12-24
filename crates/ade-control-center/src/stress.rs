//! The collision sweep (ISC-27/28/29): every scope rendered through the real view at the window's
//! minimum size, over a fixture built to hurt: long versions, long paths, long descriptions, nine
//! jobs, a toast and a state warning at once, findings with long remediation, a live search.
//!
//! Rune reports every laid-out element, text included, so the invariant covers what is drawn and
//! not only what assistive technology sees: nothing visible runs past the window's right edge,
//! no two pieces of text overlap, and no key is used twice.

use crate::app::LocalState;
use crate::data::{ProjectSummary, Shared};
use crate::testkit::{cap, edit, Ui};
use ade_core::gui::insights::{Insight, InsightAction};
use ade_core::gui::inventory::{CapabilityStatus, CAPABILITIES, CAPABILITY_GROUPS};
use ade_core::gui::jobs::{Job, JobStatus};
use ade_core::gui::verdict::AttentionRank;
use ade_core::types::{Finding, FindingLevel};

const MIN_WINDOW: (f32, f32) = (860.0, 560.0);
const DEFAULT_WINDOW: (f32, f32) = (1100.0, 740.0);

const LONG_PATH: &str =
    "/var/folders/7f/jzgryp5n1_j2hjp_x2d1z36c0000gn/T/claude-code-2.1.278-arm64/bin/claude";
const LONG_DESCRIPTION: &str =
    "Anthropic's coding harness CLI, installed globally through npm with \
    the bundled ripgrep, the managed settings overlay and every plugin this machine has ever \
    enabled, which makes this description far longer than any row was designed for";

fn job(n: usize, action: &str, capability_id: &str, status: JobStatus) -> Job {
    let mut log: Vec<String> = (0..6)
        .map(|i| format!("npm notice line {i} of the {action} log for {capability_id}"))
        .collect();
    log.push(format!(
        "npm error A complete log of this run can be found in: /Users/owner/.npm/_logs/2026-08-01T16_56_00_031Z-debug-{n}.log and it keeps going past any sane width"
    ));
    Job {
        id: format!("job-{n:02}"),
        capability_id: capability_id.to_string(),
        action: action.to_string(),
        status,
        started_at: format!("2026-09-22T10:{n:02}:00Z"),
        finished_at: (status != JobStatus::Running).then(|| format!("2026-09-22T10:{n:02}:30Z")),
        exit_code: match status {
            JobStatus::Running => None,
            JobStatus::Ok => Some(0),
            JobStatus::Error => Some(243),
        },
        log,
    }
}

/// The fixture: every capability, with the worst strings the real world has
/// produced (and a little worse), on the scope under test.
pub fn stress_shared(scope: &str) -> Shared {
    let mut caps: Vec<CapabilityStatus> = CAPABILITIES.iter().map(|def| cap(def.id)).collect();
    for c in caps.iter_mut() {
        match c.id.as_str() {
            "claude-code" => {
                c.version =
                    Some("2.1.278 (Claude Code, build 20260901.1, arm64-apple-darwin)".into());
                c.path = Some(LONG_PATH.to_string());
                c.pkg =
                    Some("@anthropic-ai/claude-code-with-an-unreasonably-long-package-name".into());
                c.description = LONG_DESCRIPTION.to_string();
                c.running = Some(true);
                c.latest_version = Some("2.1.300".into());
                c.update_available = true;
                c.issues.push(Finding {
                    level: FindingLevel::Warn,
                    message: "The managed settings overlay at /Library/Application Support/ClaudeCode/managed-settings.json disagrees with the user settings about permissions.deny".into(),
                    remediation: Some("Reconcile the two files, then run `claude doctor` to confirm the merged view is the one you expect before the next session starts.".into()),
                });
            }
            "nono" => {
                c.installed = false;
                c.version = None;
            }
            "openwiki" => {
                c.version = None;
                c.issues.push(Finding {
                    level: FindingLevel::Error,
                    message: "OpenWiki is on PATH but its version probe failed (exit 243) after the last install attempt wrote a partial node_modules tree".into(),
                    remediation: Some("Reinstall: npm install -g openwiki".into()),
                });
            }
            _ => {}
        }
    }
    let jobs = vec![
        job(1, "install", "openwiki", JobStatus::Error),
        job(2, "update", "pi", JobStatus::Ok),
        job(3, "install", "antigravity", JobStatus::Ok),
        job(4, "update", "codex", JobStatus::Ok),
        job(5, "update", "claude-code", JobStatus::Running),
        job(6, "install", "cursor", JobStatus::Error),
        job(7, "install", "hermes", JobStatus::Ok),
        job(8, "update", "opencode", JobStatus::Ok),
        job(9, "install", "nono", JobStatus::Error),
    ];
    let insight = Insight {
        id: "stress:token-efficiency".to_string(),
        group_id: "token-efficiency",
        group_name: "Token Efficiency",
        headline: "Token Efficiency saved 310.4M tokens across 371,700 commands this quarter (49.3% average reduction), which is more than the whole context budget of every session combined.".to_string(),
        evidence: "rtk gain --format json".to_string(),
        action: Some(InsightAction {
            label: "Open Token Efficiency".to_string(),
            group_id: "token-efficiency".to_string(),
        }),
        rank: AttentionRank::Insight,
    };
    Shared {
        capabilities: caps,
        have_first_detection: true,
        scope: scope.to_string(),
        last_detection_at: None,
        projects: vec![
            ProjectSummary {
                id: "ade-bootstrapper".into(),
                dir: "/Users/owner/Code/p4gs/ADE-Bootstrapper".into(),
                config_ok: true,
            },
            ProjectSummary {
                id: "a-project-whose-directory-is-nested-very-deep".into(),
                dir: "/Users/owner/Code/clients/enterprise/platform/services/identity/provider/gateway/edge".into(),
                config_ok: false,
            },
        ],
        jobs,
        toast: Some(
            "Checked for updates: 3 providers can be updated, 1 provider could not be reached (network timeout after 30s)"
                .into(),
        ),
        state_warning: Some(
            "gui.json could not be written: Permission denied (os error 13) at /Users/owner/Library/Application Support/ade/gui.json"
                .into(),
        ),
        insights: vec![insight],
        ..Shared::default()
    }
}

pub fn stress_local() -> LocalState {
    LocalState {
        query: edit("c"),
        ..LocalState::default()
    }
}

fn every_scope() -> impl Iterator<Item = &'static str> {
    ["overview", "projects", "activity"]
        .into_iter()
        .chain(CAPABILITY_GROUPS.iter().map(|g| g.id))
}

fn sweep(size: (f32, f32)) {
    let mut failures = Vec::new();
    for scope in every_scope() {
        for dark in [true, false] {
            let mut ui = Ui::with_local(stress_shared(scope), stress_local(), size, dark);
            let theme = if dark { "dark" } else { "light" };
            failures.extend(
                ui.violations()
                    .into_iter()
                    .map(|v| format!("[{scope} {theme}] {v}")),
            );
        }
    }
    assert!(
        failures.is_empty(),
        "{} violation(s)\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn nothing_overflows_or_overlaps_on_any_scope_at_the_minimum_window() {
    sweep(MIN_WINDOW);
}

#[test]
fn nothing_overflows_or_overlaps_on_any_scope_at_the_default_window() {
    sweep(DEFAULT_WINDOW);
}
