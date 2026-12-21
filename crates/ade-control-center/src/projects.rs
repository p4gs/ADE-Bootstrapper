//! Projects: register a repo, see which capability groups each one has wired, and manage its
//! modules.

use crate::app::{EngineCmd, Model};
use crate::data::{ProjectReport, ProjectSummary, Shared};
use crate::icons::icon;
use crate::theme::{self, Palette};
use crate::ui::{
    button, card, chip, fixed, issue_line, line, para, pressable, section_heading, spacer,
    status_dot, Dot,
};
use ade_core::gui::inventory::{CapabilityGroup, CAPABILITY_GROUPS};
use ade_core::gui::stats::{module_for_group, module_state_covers};
use ade_core::gui::views::group_icon;
use ade_core::report::StatusRow;
use ade_core::types::FindingLevel;
use rune::{col, el, row, text_input, El, Tx};
use rune_kit_core::{Kit, Switch};

/// What one cell of the coverage matrix knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixCell {
    Wired,
    NotWired,
    /// No module governs this group.
    NotApplicable,
    /// The project has not been inspected, or its report lacks the module.
    Unknown,
}

pub fn matrix_cell(report: Option<&ProjectReport>, group_id: &str) -> MatrixCell {
    let Some(module_id) = module_for_group(group_id) else {
        return MatrixCell::NotApplicable;
    };
    match report.and_then(|r| r.modules.iter().find(|row| row.id == module_id)) {
        Some(row) if module_state_covers(&row.state) => MatrixCell::Wired,
        Some(_) => MatrixCell::NotWired,
        None => MatrixCell::Unknown,
    }
}

fn cell_hover_text(cell: MatrixCell) -> &'static str {
    match cell {
        MatrixCell::Wired => "wired",
        MatrixCell::NotWired => "not wired",
        MatrixCell::NotApplicable => "not applicable — no module governs this capability",
        MatrixCell::Unknown => "not yet known — inspect this project to check",
    }
}

fn project_short_name(dir: &str) -> &str {
    dir.rsplit('/').find(|part| !part.is_empty()).unwrap_or(dir)
}

fn register(m: &mut Model, _tx: &mut Tx) {
    let dir = m.local.project_input.text.trim().to_string();
    if !dir.is_empty() {
        m.local.project_input = Default::default();
        m.emit(EngineCmd::RegisterProject(dir));
    }
}

pub fn projects_view(p: &Palette, k: &Kit, m: &Model) -> El {
    let shared = &m.snapshot;
    let input = row()
        .w(460.0)
        .shrink()
        .h(28.0)
        .px(theme::S8)
        .items_center()
        .radius(theme::RADIUS_CONTROL)
        .fill(p.inset)
        .border(1.0, p.line)
        .child(
            text_input(&m.local.project_input, theme::regular(theme::SIZE_BODY))
                .key("Project path")
                .label("Project path")
                .placeholder("/absolute/path/to/an/ade-bootstrapped/repo", p.muted)
                .color(p.text)
                .caret(p.accent, p.accent.alpha(0.35))
                .grow(1.0)
                .on_edit(|m: &mut Model| &mut m.local.project_input)
                .on_submit(register),
        );
    let ready = !m.local.project_input.text.trim().is_empty();
    let page = col().w_full().gap(theme::S8).child(
        row()
            .w_full()
            .gap(theme::S8)
            .items_center()
            .child(input)
            .child(button(
                p,
                "Add project",
                "Register project",
                Some(p.accent),
                ready,
                register,
            )),
    );
    if shared.projects.is_empty() {
        return page.child(para(
            "No projects registered — add an ade-bootstrapped repo to manage its modules here.",
            theme::regular(theme::SIZE_BODY),
            p.muted,
        ));
    }
    page.child(section_heading(p, "Coverage Matrix"))
        .child(coverage_matrix(p, shared))
        .child(section_heading(p, "Registered Projects").mt(theme::S12))
        .children(shared.projects.iter().map(|project| {
            let armed = m.local.confirm_remove_ade.as_deref() == Some(project.id.as_str());
            project_card(p, k, shared, project, armed)
        }))
}

const NAME_WIDTH: f32 = 128.0;
const CELL: f32 = 22.0;

/// Projects down, capability groups across. Headers are the groups' icons, since eleven names
/// would never fit a window.
fn coverage_matrix(p: &Palette, shared: &Shared) -> El {
    let line_of = || row().gap(theme::S8).items_center();
    let header = line_of()
        .child(fixed("PROJECT", theme::regular(9.5).tracking(0.8), p.faint_text).w(NAME_WIDTH))
        .children(CAPABILITY_GROUPS.iter().map(|group| {
            row()
                .key(format!("matrix-head-{}", group.id))
                .role("columnheader")
                .label(group.name)
                .help(group.name)
                .size(CELL, CELL)
                .items_center()
                .justify_center()
                .child(icon(group_icon(group.id), 14.0, p.muted))
        }));
    let rows = shared.projects.iter().map(|project| {
        let report = shared.reports.get(&project.id);
        line_of()
            .child(
                line(
                    project_short_name(&project.dir),
                    theme::semibold(theme::SIZE_BODY),
                    p.text,
                )
                .key(format!("matrix-name-{}", project.id))
                .w(NAME_WIDTH)
                .help(&project.dir),
            )
            .children(
                CAPABILITY_GROUPS
                    .iter()
                    .map(|g| matrix_button(p, project, g, matrix_cell(report, g.id))),
            )
    });
    card(p, None, theme::S12).child(
        row()
            .key("coverage-matrix")
            .w_full()
            .scroll_x()
            .child(col().gap(theme::S6).child(header).children(rows)),
    )
}

fn matrix_button(
    p: &Palette,
    project: &ProjectSummary,
    group: &CapabilityGroup,
    cell: MatrixCell,
) -> El {
    let mark = match cell {
        // Healthy is silent: a small muted dot, never a wall of green.
        MatrixCell::Wired => el().size(6.0, 6.0).radius(3.0).fill(p.muted),
        MatrixCell::NotWired => status_dot(p, Dot::Warn),
        MatrixCell::NotApplicable | MatrixCell::Unknown => el().size(7.0, 1.6).fill(p.faint_text),
    };
    let scope = group.id.to_string();
    let e = row()
        .size(CELL, CELL)
        .items_center()
        .justify_center()
        .hover_fill(p.row_hover)
        .help(cell_hover_text(cell))
        .child(mark);
    pressable(
        e,
        p,
        &format!("Open {} for {}", group.name, project.dir),
        theme::RADIUS_CONTROL,
        true,
        move |m: &mut Model, _| m.emit(EngineCmd::SetScope(scope.clone())),
    )
    .description(cell_hover_text(cell))
}

/// "Forget" only stops tracking the repo here; "Remove ADE" rewrites the repo, so it is named for
/// what it destroys and takes two presses.
fn removal_buttons(p: &Palette, project: &ProjectSummary, armed: bool) -> [El; 2] {
    let (dir, id) = (&project.dir, project.id.clone());
    if armed {
        return [
            button(
                p,
                "Confirm remove ADE",
                &format!("Withdraw ade from {dir}"),
                Some(p.err),
                true,
                move |m, _| {
                    m.local.confirm_remove_ade = None;
                    m.emit(EngineCmd::RemoveAde(id.clone()));
                },
            ),
            button(
                p,
                "Cancel",
                &format!("Cancel removing ade from {dir}"),
                None,
                true,
                |m, _| {
                    m.local.confirm_remove_ade = None;
                },
            ),
        ];
    }
    let forget = id.clone();
    [
        button(
            p,
            "Remove ADE…",
            &format!("Withdraw ade's files and managed blocks from {dir}"),
            None,
            project.config_ok,
            move |m, _| m.local.confirm_remove_ade = Some(id.clone()),
        ),
        button(
            p,
            "Forget",
            &format!("Stop tracking {dir} here — the repo is not changed"),
            None,
            true,
            move |m, _| m.emit(EngineCmd::UnregisterProject(forget.clone())),
        ),
    ]
}

fn project_card(
    p: &Palette,
    k: &Kit,
    shared: &Shared,
    project: &ProjectSummary,
    armed: bool,
) -> El {
    let report = shared.reports.get(&project.id);
    let loading = shared.pending.contains(&format!("report-{}", project.id));
    let inspect = match (loading, report) {
        (true, _) => "Loading…",
        (false, Some(_)) => "Reload",
        (false, None) => "Inspect",
    };
    let id = project.id.clone();
    let head = row()
        .w_full()
        .gap(theme::S8)
        .items_center()
        .child(status_dot(
            p,
            if project.config_ok { Dot::Ok } else { Dot::Err },
        ))
        .child(
            line(&project.dir, theme::semibold(theme::SIZE_BODY), p.text)
                .key(format!("project-dir-{}", project.id))
                .help(&project.dir),
        )
        .child(spacer())
        .child(button(
            p,
            inspect,
            &format!("Inspect project {}", project.dir),
            None,
            !loading,
            move |m, _| {
                m.emit(EngineCmd::LoadReport(id.clone()));
            },
        ))
        .children(removal_buttons(p, project, armed));
    let mut out = card(p, (!project.config_ok).then_some(p.tint_err), theme::S12)
        .gap(theme::S6)
        .child(head);
    if let Some(error) = shared.report_errors.get(&project.id) {
        out = out.child(para(error, theme::regular(theme::SIZE_CAPTION), p.err));
    }
    if let Some(report) = report {
        let verdict = if report.verify_ok {
            chip("verify PASS", p.ok)
        } else {
            chip("verify FAIL", p.err)
        };
        out = out.child(row().child(verdict)).children(
            report
                .modules
                .iter()
                .map(|module| module_row(p, k, project, module)),
        );
    }
    out
}

fn module_row(p: &Palette, k: &Kit, project: &ProjectSummary, module: &StatusRow) -> El {
    let ax = format!("Enable module {} in {}", module.id, project.dir);
    let (project_id, module_id, enabled) = (project.id.clone(), module.id.clone(), !module.enabled);
    let toggle = Switch::new(module.enabled)
        .key(ax.clone())
        .label(ax)
        .hide_label()
        .track_on_color(p.accent)
        .on_toggle(move |m: &mut Model| {
            m.emit(EngineCmd::SetModuleEnabled {
                project_id: project_id.clone(),
                module_id: module_id.clone(),
                enabled,
            });
        })
        .build(k);
    let head = row()
        .w_full()
        .gap(theme::S8)
        .items_center()
        .child(toggle)
        .child(fixed(&module.id, theme::semibold(theme::SIZE_BODY), p.text))
        .child(fixed(
            &module.state,
            theme::regular(theme::SIZE_CAPTION),
            p.muted,
        ))
        .child(line(
            &module.title,
            theme::regular(theme::SIZE_CAPTION),
            p.faint_text,
        ));
    let findings = module
        .findings
        .iter()
        .filter(|f| f.level != FindingLevel::Ok);
    col()
        .w_full()
        .gap(theme::S4)
        .child(head)
        .children(findings.map(|finding| issue_line(p, finding).pl(theme::S20)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::ProjectReport;
    use ade_core::report::StatusRow;

    fn report_with(rows: &[(&str, &str)]) -> ProjectReport {
        ProjectReport {
            verify_ok: true,
            modules: rows
                .iter()
                .map(|(id, state)| StatusRow {
                    id: id.to_string(),
                    title: format!("{id} title"),
                    enabled: state != &"disabled",
                    state: state.to_string(),
                    findings: Vec::new(),
                })
                .collect(),
        }
    }

    /// The parity proof: `matrix_cell` classifies a `StatusRow` exactly the
    /// way `ade status` (the CLI) would print it for the same row — both
    /// read `row.state` through `module_state_covers`, the identical
    /// function `stats::project_coverage`'s own Tier-1 tile already uses.
    /// `ade status`'s own human line is `"  {state:<12} {id} — {title}"`
    /// (`crates/ade/src/main.rs`) — printing "applied"/"degraded" verbatim
    /// is exactly what `Wired` asserts here, and "not-applied"/"disabled"
    /// verbatim is exactly what `NotWired` asserts.
    #[test]
    fn matrix_cell_classifies_exactly_like_ade_status_prints_the_same_row() {
        for state in ["applied", "degraded"] {
            let report = report_with(&[("secrets", state)]);
            assert_eq!(
                matrix_cell(Some(&report), "secret-scanning"),
                MatrixCell::Wired,
                "ade status would print '{state}' for secrets — a covering state"
            );
        }
        for state in ["not-applied", "disabled"] {
            let report = report_with(&[("secrets", state)]);
            assert_eq!(
                matrix_cell(Some(&report), "secret-scanning"),
                MatrixCell::NotWired,
                "ade status would print '{state}' for secrets — a non-covering state"
            );
        }
    }

    #[test]
    fn matrix_cell_is_not_applicable_for_groups_with_no_governing_module() {
        let report = report_with(&[("secrets", "applied")]);
        // codebase-wiki, semantic-search, coding-harness, hook-orchestration,
        // and agent-security-rules have no `module_for_group` mapping at all
        // — the exact five `stats::module_for_group`'s own doc table names.
        for group_id in [
            "codebase-wiki",
            "semantic-search",
            "coding-harness",
            "hook-orchestration",
            "agent-security-rules",
        ] {
            assert_eq!(
                matrix_cell(Some(&report), group_id),
                MatrixCell::NotApplicable,
                "{group_id} has no governing module"
            );
        }
    }

    #[test]
    fn matrix_cell_is_unknown_before_a_project_is_inspected() {
        // A group WITH a real module mapping, but no report at all — the
        // project has never been inspected this session.
        assert_eq!(matrix_cell(None, "secret-scanning"), MatrixCell::Unknown);
    }

    #[test]
    fn project_short_name_takes_the_last_path_component() {
        assert_eq!(
            project_short_name("/Users/owner/code/example-repo"),
            "example-repo"
        );
        assert_eq!(
            project_short_name("/Users/owner/code/example-repo/"),
            "example-repo"
        );
        assert_eq!(project_short_name("no-slashes"), "no-slashes");
    }
}
