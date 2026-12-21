//! The Overview: one screen that answers, in order, the verdict sentence, what needs attention,
//! and how each capability group is covered. Healthy is silent: colour and marks are spent only
//! where something is wrong.
//!
//! Everything shown is computed by `build_verdict` in ade-core; this file never recomputes health.

use crate::app::{EngineCmd, Model};
use crate::icons::icon;
use crate::modals::default_selection;
use crate::theme::{self, Palette};
use crate::ui::{
    button, card, content_column, fixed, ghost, hairline, line, para, pressable, section_heading,
    spacer, spinner, status_dot, tone_pair, Act, Dot,
};
use ade_core::gui::insights::Insight;
use ade_core::gui::verdict::{
    bulk_install_candidates, AttentionItem, CoverageRow, CoverageState, HealthCounts,
    HealthVerdict, Verdict,
};
use ade_core::gui::views::{fix_panel_model, overview_tiles, Icon, StatTile, Tone};
use ade_core::types::FindingLevel;
use rune::{col, el, row, El, Transition};
use rune_kit_core::Kit;
use std::collections::HashSet;

/// Everything the page needs, so tests can put it in any state.
pub struct OverviewState<'a> {
    pub verdict: &'a HealthVerdict,
    pub checking: bool,
    pub check_failed: Option<&'a str>,
    pub bulk_installable: usize,
    pub busy: HashSet<&'a str>,
    pub insights: &'a [Insight],
    pub dismissed: &'a HashSet<String>,
    pub selected_attention: Option<&'a str>,
    pub running_jobs: usize,
}

impl<'a> OverviewState<'a> {
    pub fn of(m: &'a Model, verdict: &'a HealthVerdict, running_jobs: usize) -> OverviewState<'a> {
        let s = &m.snapshot;
        OverviewState {
            verdict,
            checking: s.detecting && !s.have_first_detection,
            check_failed: None,
            bulk_installable: bulk_install_candidates(&s.capabilities)
                .iter()
                .filter(|c| c.automatable())
                .count(),
            busy: m.busy(),
            insights: &s.insights,
            dismissed: &s.dismissed_insights,
            selected_attention: m.local.selected_attention.as_deref(),
            running_jobs,
        }
    }
}

/// What identifies an item across frames: its capability, or its group when the whole group is
/// the gap.
fn attention_key(item: &AttentionItem) -> &str {
    if item.capability_id.is_empty() {
        &item.group_id
    } else {
        &item.capability_id
    }
}

enum AttentionBox<'a> {
    Checking { prior: Vec<&'a AttentionItem> },
    Items(Vec<&'a AttentionItem>),
    AllClear,
    CheckFailed(&'a str),
}

fn attention_box<'a>(state: &OverviewState<'a>) -> AttentionBox<'a> {
    if let Some(error) = state.check_failed {
        return AttentionBox::CheckFailed(error);
    }
    let items: Vec<&AttentionItem> = state.verdict.action_items().collect();
    if state.checking || state.verdict.verdict == Verdict::Unknown {
        AttentionBox::Checking { prior: items }
    } else if items.is_empty() {
        AttentionBox::AllClear
    } else {
        AttentionBox::Items(items)
    }
}

const FRESH_MACHINE_OK_RATIO: f64 = 0.2;

/// At most a fifth of what is enabled works: welcome the owner instead of listing failures at them.
fn is_fresh_machine(counts: &HealthCounts) -> bool {
    counts.enabled > 0 && f64::from(counts.ok) <= f64::from(counts.enabled) * FRESH_MACHINE_OK_RATIO
}

fn ask_bulk_install() -> impl Act {
    |m: &mut Model, _: &mut rune::Tx| {
        m.local.bulk_selected = Some(default_selection(&bulk_install_candidates(
            &m.snapshot.capabilities,
        )));
    }
}

pub fn overview(p: &Palette, k: &Kit, width: f32, state: &OverviewState<'_>) -> El {
    let verdict = state.verdict;
    // A headline from a pass that then failed is stale, so it loses its weight.
    let headline_ink = if state.check_failed.is_some() {
        p.muted
    } else {
        p.text
    };
    let mut page = content_column().child(
        para(
            &verdict.headline,
            theme::semibold(theme::SIZE_DISPLAY),
            headline_ink,
        )
        .role("heading"),
    );
    if !verdict.detail.is_empty() {
        page = page
            .child(para(&verdict.detail, theme::regular(theme::SIZE_BODY), p.muted).pt(theme::S4));
    }
    page = page
        .child(stat_tiles(p, width, &overview_tiles(verdict, state.running_jobs)).pt(theme::S12));

    let shown = attention_box(state);
    if matches!(shown, AttentionBox::Items(_)) && is_fresh_machine(&verdict.counts) {
        page = page.child(
            col()
                .w_full()
                .pt(theme::S16)
                .child(welcome_banner(p, state.bulk_installable)),
        );
    }
    page = page.child(
        col()
            .w_full()
            .pt(theme::S16)
            .child(attention_card(p, k, width, shown, state)),
    );

    let insights: Vec<&Insight> = state
        .insights
        .iter()
        .filter(|insight| !state.dismissed.contains(&insight.id))
        .take(5)
        .collect();
    if !insights.is_empty() {
        page = page.child(section(
            p,
            "Insights",
            insights.into_iter().map(|i| insight_row(p, i, true)),
        ));
    }
    if !verdict.coverage.is_empty() {
        page = page.child(section(
            p,
            "Coverage",
            verdict.coverage.iter().map(|r| coverage_row(p, r)),
        ));
    }
    // Exporting evidence is rare, so it sits last, in every state, a broken one included.
    page.child(row().w_full().pt(theme::S20).justify_end().child(ghost(
        p,
        "Export report",
        "Export posture report",
        p.muted,
        true,
        |m, _| m.emit(EngineCmd::ExportPosture),
    )))
}

/// A heading over a card of hairline-separated rows.
pub fn section(p: &Palette, title: &str, rows: impl Iterator<Item = El>) -> El {
    let mut body = card(p, None, theme::S12);
    for (index, r) in rows.enumerate() {
        if index > 0 {
            body = body.child(hairline(p));
        }
        body = body.child(r);
    }
    col()
        .w_full()
        .pt(theme::S20)
        .gap(theme::S6)
        .child(section_heading(p, title))
        .child(body)
}

fn attention_card(
    p: &Palette,
    k: &Kit,
    width: f32,
    shown: AttentionBox<'_>,
    state: &OverviewState<'_>,
) -> El {
    let tint = match &shown {
        AttentionBox::Items(items) if items.iter().any(|i| i.level == FindingLevel::Error) => {
            Some(p.tint_err)
        }
        AttentionBox::Items(_) => Some(p.tint_warn),
        AttentionBox::AllClear => Some(p.tint_ok),
        AttentionBox::Checking { .. } => None,
        AttentionBox::CheckFailed(_) => Some(p.tint_err),
    };
    // While checking the population is stale, and after a failure it is unknown: no bulk offer.
    let settled = matches!(shown, AttentionBox::Items(_) | AttentionBox::AllClear);
    let mut out = card(p, tint, theme::S12)
        .key("attention-box")
        .child(match shown {
            AttentionBox::Checking { prior } => checking(p, k, &prior),
            AttentionBox::Items(items) => attention_split(p, k, width, &items, state),
            AttentionBox::AllClear => all_clear(p, &state.verdict.counts),
            AttentionBox::CheckFailed(error) => check_failed(p, error),
        });
    if settled && state.bulk_installable >= 2 {
        let n = state.bulk_installable;
        let words = format!("{n} {} missing", plural(n, "capability", "capabilities"));
        out = out.child(hairline(p).mt(theme::S8)).child(
            row()
                .w_full()
                .pt(theme::S6)
                .items_center()
                .child(fixed(words, theme::regular(theme::SIZE_CAPTION), p.muted))
                .child(spacer())
                .child(ghost(
                    p,
                    "Install all missing…",
                    "Install all missing",
                    p.info,
                    true,
                    ask_bulk_install(),
                )),
        );
    }
    out
}

fn checking(p: &Palette, k: &Kit, prior: &[&AttentionItem]) -> El {
    let mut out = col().w_full().gap(theme::S4).child(
        row()
            .gap(theme::S8)
            .items_center()
            .child(spinner(k, theme::SIZE_BODY, p.muted))
            .child(fixed(
                "Checking your environment…",
                theme::regular(theme::SIZE_BODY),
                p.muted,
            )),
    );
    // A re-check keeps the last pass's items, dimmed: stale beats blank.
    if !prior.is_empty() {
        out = out.child(attention_list(p, prior, None).opacity(0.55));
    }
    out
}

fn welcome_banner(p: &Palette, bulk_installable: usize) -> El {
    let mut content = row()
        .w_full()
        .min_h(theme::ROW_HEIGHT)
        .gap(theme::S12)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(theme::S2)
                .child(line(
                    "Welcome to ADE.",
                    theme::semibold(theme::SIZE_BODY),
                    p.text,
                ))
                .child(line(
                    "Let's get your development environment covered.",
                    theme::regular(theme::SIZE_CAPTION),
                    p.muted,
                )),
        );
    if bulk_installable > 0 {
        let label = "Set up your environment";
        content = content.child(button(
            p,
            label,
            label,
            Some(p.accent),
            true,
            ask_bulk_install(),
        ));
    }
    card(p, Some(p.tint_info), theme::S12).child(content)
}

const MIN_TILE: f32 = 150.0;

/// Four across while each tile stays readable, otherwise two rows of two.
fn stat_tiles(p: &Palette, width: f32, tiles: &[StatTile]) -> El {
    let count = tiles.len().max(1);
    let fits = width >= count as f32 * MIN_TILE + theme::S12 * (count as f32 - 1.0);
    col()
        .w_full()
        .gap(theme::S12)
        .children(tiles.chunks(if fits { count } else { 2 }).map(|chunk| {
            row()
                .w_full()
                .gap(theme::S12)
                .equal_columns(chunk.len())
                .children(chunk.iter().map(|tile| stat_tile(p, tile)))
        }))
}

fn stat_tile(p: &Palette, tile: &StatTile) -> El {
    let (fill, ink) = match tile.tone {
        Tone::Neutral => (p.panel, p.muted),
        tone => {
            let (tint, ink) = tone_pair(p, tone);
            (theme::blend_over(p.panel, tint), ink)
        }
    };
    col()
        .key(format!("tile-{}", tile.label))
        .min_w(0.0)
        .h(96.0)
        .px(theme::S16)
        .pt(theme::S12)
        .radius(theme::RADIUS_CONTAINER)
        .fill(fill)
        .border(1.0, p.line)
        .child(icon(tile.icon, 16.0, ink))
        .child(line(
            &tile.value,
            theme::semibold(theme::SIZE_DISPLAY).lh(30.0),
            p.text,
        ))
        .child(line(
            &tile.label,
            theme::regular(theme::SIZE_BODY).lh(17.0),
            p.text,
        ))
        .child(line(
            &tile.caption,
            theme::regular(theme::SIZE_CAPTION).lh(14.0),
            p.muted,
        ))
}

/// The ranked list beside the panel that fixes the selected item.
fn attention_split(
    p: &Palette,
    k: &Kit,
    width: f32,
    items: &[&AttentionItem],
    state: &OverviewState<'_>,
) -> El {
    let selected = state
        .selected_attention
        .and_then(|key| items.iter().copied().find(|i| attention_key(i) == key))
        .unwrap_or(items[0]);
    let panel_width = ((width - 28.0) * 0.42).clamp(260.0, 360.0);
    row()
        .w_full()
        .gap(theme::S8)
        .items_stretch()
        .child(
            attention_list(p, items, Some(attention_key(selected)))
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        .child(el().w(1.0).fill(p.hairline))
        .child(fix_panel(p, k, selected, state).w(panel_width - theme::S8))
}

fn attention_list(p: &Palette, items: &[&AttentionItem], selected: Option<&str>) -> El {
    let mut list = col().w_full().role("list").label("Needs attention");
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            list = list.child(hairline(p));
        }
        list = list.child(attention_row(
            p,
            item,
            selected == Some(attention_key(item)),
        ));
    }
    list
}

fn attention_row(p: &Palette, item: &AttentionItem, selected: bool) -> El {
    let (dot, tone) = if item.level == FindingLevel::Error {
        (Dot::Err, Tone::Err)
    } else {
        (Dot::Warn, Tone::Warn)
    };
    let caption = item.note.as_deref().unwrap_or(&item.why);
    let mut words = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(theme::S2)
        .child(line(&item.title, theme::semibold(theme::SIZE_BODY), p.text));
    if !caption.is_empty() {
        words = words.child(line(caption, theme::regular(theme::SIZE_CAPTION), p.muted));
    }
    let e = row()
        .w_full()
        .h(theme::ROW_HEIGHT)
        .px(theme::S12)
        .gap(theme::S8)
        .items_center()
        .child(status_dot(p, dot))
        .child(words);
    let e = if selected {
        e.fill(tone_pair(p, tone).0)
    } else {
        e.hover_fill(p.row_hover)
    };
    let key = attention_key(item).to_string();
    pressable(
        e,
        p,
        &format!("Attention {}", item.title),
        theme::RADIUS_CONTROL,
        true,
        move |m: &mut Model, _| {
            m.local.selected_attention = Some(key.clone());
        },
    )
    .a11y_selected(selected)
}

fn fix_panel(p: &Palette, k: &Kit, item: &AttentionItem, state: &OverviewState<'_>) -> El {
    let model = fix_panel_model(item);
    let (tint, ink) = tone_pair(p, model.tone);
    let eyebrow = row()
        .self_start()
        .px(theme::S4)
        .py(theme::S2)
        .radius(8.0)
        .fill(tint)
        .child(fixed(
            model.eyebrow.to_uppercase(),
            theme::semibold(9.0),
            ink,
        ));
    let mut out = col()
        .key("fix-panel")
        .gap(theme::S6)
        .child(eyebrow)
        .child(para(
            &model.headline,
            theme::semibold(theme::SIZE_SECTION),
            p.text,
        ))
        .child(para(&model.why, theme::regular(theme::SIZE_BODY), p.muted));
    if let Some(note) = &model.note {
        out = out.child(para(note, theme::regular(theme::SIZE_CAPTION), p.muted));
    }
    if let Some(command) = &model.command {
        let copied = command.clone();
        out = out
            .child(fixed(
                "To fix this, run:",
                theme::regular(theme::SIZE_CAPTION),
                p.muted,
            ))
            .child(
                row()
                    .w_full()
                    .px(theme::S12)
                    .py(theme::S4)
                    .gap(theme::S8)
                    .items_center()
                    .radius(theme::RADIUS_CONTROL)
                    .fill(p.inset)
                    .border(1.0, p.line)
                    .child(
                        para(command, theme::mono(theme::SIZE_CAPTION), p.text)
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0),
                    )
                    .child(ghost(
                        p,
                        "Copy",
                        "Copy fix command",
                        p.muted,
                        true,
                        move |_, tx| tx.copy(copied.clone()),
                    )),
            );
    }
    if let Some(guidance) = &model.guidance {
        out = out.child(para(guidance, theme::regular(theme::SIZE_BODY), p.text));
    }
    if let (Some(label), Some(id), Some(action)) =
        (&model.run_label, &model.capability_id, model.lifecycle)
    {
        out = out.child(if state.busy.contains(id.as_str()) {
            row()
                .gap(theme::S8)
                .items_center()
                .child(spinner(k, 14.0, p.muted))
                .child(fixed(
                    "working…",
                    theme::regular(theme::SIZE_CAPTION),
                    p.muted,
                ))
        } else {
            let id = id.clone();
            row().child(button(
                p,
                label,
                label,
                Some(p.accent),
                true,
                move |m, _| {
                    m.emit(EngineCmd::StartAction {
                        id: id.clone(),
                        action,
                    });
                },
            ))
        });
    }
    out
}

/// One insight. `navigate` offers its action; a group's own page leaves it out, since the action
/// would only lead back there.
pub fn insight_row(p: &Palette, insight: &Insight, navigate: bool) -> El {
    let id = insight.id.clone();
    let mut e = row()
        .w_full()
        .min_h(theme::ROW_HEIGHT)
        .gap(theme::S8)
        .items_center()
        .child(
            line(&insight.headline, theme::regular(theme::SIZE_BODY), p.text)
                .key(format!("insight-{}", insight.id))
                .grow(1.0)
                .help_when_truncated(&insight.headline),
        )
        .child(ghost(
            p,
            "Dismiss",
            &format!("Dismiss insight {}", insight.id),
            p.muted,
            true,
            move |m, _| {
                m.emit(EngineCmd::DismissInsight(id.clone()));
            },
        ));
    if let Some(action) = insight.action.as_ref().filter(|_| navigate) {
        let scope = action.group_id.clone();
        let ax = format!("Insight {}: {}", insight.id, action.label);
        e = e.child(ghost(p, &action.label, &ax, p.info, true, move |m, _| {
            m.emit(EngineCmd::SetScope(scope.clone()));
        }));
    }
    e
}

fn all_clear(p: &Palette, counts: &HealthCounts) -> El {
    let (capabilities, areas) = (counts.enabled as usize, counts.groups_covered);
    let detail = format!(
        "{capabilities} {} across {areas} {}",
        plural(capabilities, "capability", "capabilities"),
        plural(areas, "area", "areas"),
    );
    row()
        .w_full()
        .h(theme::ROW_HEIGHT)
        .gap(theme::S8)
        .items_center()
        .child(
            // The payoff moment: the check grows in when the last gap closes.
            row()
                .key("all-clear-mark")
                .transition(Transition::scale(0.85))
                .child(icon(Icon::Check, 16.0, p.ok)),
        )
        .child(
            col()
                .gap(theme::S2)
                .child(line(
                    "Everything is covered.",
                    theme::semibold(theme::SIZE_BODY),
                    p.text,
                ))
                .child(line(detail, theme::regular(theme::SIZE_CAPTION), p.muted)),
        )
}

fn check_failed(p: &Palette, error: &str) -> El {
    row()
        .w_full()
        .min_h(theme::ROW_HEIGHT)
        .gap(theme::S8)
        .items_center()
        .child(status_dot(p, Dot::Err))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(theme::S2)
                .child(line(
                    "The last check failed.",
                    theme::semibold(theme::SIZE_BODY),
                    p.text,
                ))
                .child(line(error, theme::regular(theme::SIZE_CAPTION), p.muted)),
        )
        .child(button(
            p,
            "Retry",
            "Retry check",
            Some(p.accent),
            true,
            |m, _| m.emit(EngineCmd::Refresh),
        ))
}

fn coverage_row(p: &Palette, r: &CoverageRow) -> El {
    let (mark, ink) = match r.state {
        CoverageState::Broken => (Some(Dot::Err), p.err),
        CoverageState::Uncovered => (Some(Dot::Warn), p.warn),
        CoverageState::Covered => (None, p.text),
        CoverageState::Off => (None, p.disabled_text),
    };
    let name_ink = if r.state == CoverageState::Off {
        p.disabled_text
    } else {
        p.text
    };
    let body = theme::regular(theme::SIZE_BODY);
    let mut e = row()
        .w_full()
        .h(theme::COVERAGE_ROW_HEIGHT)
        .px(theme::S4)
        .gap(theme::S8)
        .items_center()
        .hover_fill(p.row_hover)
        // The mark's slot is always there so names align; only a problem fills it.
        .child(mark.map_or_else(|| el().size(12.0, 12.0), |dot| status_dot(p, dot)))
        .child(fixed(&r.group_name, body, name_ink))
        .child(spacer());
    e = if r.state == CoverageState::Covered {
        e.children(r.provider.iter().map(|provider| line(provider, body, ink)))
            .children(
                r.provider_version
                    .iter()
                    .map(|version| line(version, theme::mono(theme::SIZE_CAPTION), p.muted)),
            )
    } else {
        e.child(line(&r.summary, body, ink))
    };
    let scope = r.group_id.clone();
    pressable(
        e.child(icon(Icon::ChevronRight, 12.0, p.muted)),
        p,
        &format!("Open {}", r.group_name),
        theme::RADIUS_CONTROL,
        true,
        move |m: &mut Model, _| m.emit(EngineCmd::SetScope(scope.clone())),
    )
}

pub fn plural<'a>(n: usize, one: &'a str, many: &'a str) -> &'a str {
    if n == 1 {
        one
    } else {
        many
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{healthy, three_gaps};
    use ade_core::gui::verdict::build_verdict;

    #[test]
    fn the_attention_box_picks_the_right_state() {
        let healthy = build_verdict(&healthy("overview").capabilities);
        let problems = build_verdict(&three_gaps().capabilities);
        let unknown = build_verdict(&[]);
        let insights: Vec<Insight> = Vec::new();
        let dismissed: HashSet<String> = HashSet::new();
        let state = |verdict, checking, check_failed| OverviewState {
            verdict,
            checking,
            check_failed,
            bulk_installable: 0,
            busy: HashSet::new(),
            insights: &insights,
            dismissed: &dismissed,
            selected_attention: None,
            running_jobs: 0,
        };
        assert!(matches!(
            attention_box(&state(&healthy, false, None)),
            AttentionBox::AllClear
        ));
        assert!(matches!(
            attention_box(&state(&problems, false, None)),
            AttentionBox::Items(items) if items.len() == 3
        ));
        // Checking keeps the prior items rather than blanking them.
        assert!(matches!(
            attention_box(&state(&problems, true, None)),
            AttentionBox::Checking { prior } if prior.len() == 3
        ));
        // No data at all is checking, never a false all-clear.
        assert!(matches!(
            attention_box(&state(&unknown, false, None)),
            AttentionBox::Checking { prior } if prior.is_empty()
        ));
        // A failed pass outranks everything else.
        assert!(matches!(
            attention_box(&state(&problems, true, Some("boom"))),
            AttentionBox::CheckFailed("boom")
        ));
    }

    #[test]
    fn is_fresh_machine_uses_the_documented_ratio_not_a_bare_zero() {
        let counts = |ok: u32, enabled: u32| HealthCounts {
            groups_total: 10,
            groups_covered: 0,
            enabled,
            ok,
            warnings: 0,
            errors: 0,
            missing: enabled - ok,
        };
        // Literally nothing: fresh.
        assert!(is_fresh_machine(&counts(0, 18)));
        // Exactly at the 20% boundary: still fresh (<=).
        assert!(is_fresh_machine(&counts(3, 15)));
        // One tool already present (e.g. the owner already had a harness
        // CLI) out of 18 is well under 20% — still reads as "many missing".
        assert!(is_fresh_machine(&counts(1, 18)));
        // Just over the boundary: not fresh — this is "a handful of gaps",
        // the state the existing attention-box design already handles.
        assert!(!is_fresh_machine(&counts(4, 15)));
        // A fully healthy or empty machine is never "fresh" in this sense.
        assert!(!is_fresh_machine(&counts(18, 18)));
        assert!(!is_fresh_machine(&counts(0, 0)));
    }
}
