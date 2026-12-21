//! The right pane: one provider's facts, what can be done to it, and what is wrong with it.

use crate::app::{EngineCmd, Model};
use crate::provider_list::state_tile;
use crate::theme::{self, Palette};
use crate::ui::{button, fixed, line, para, pressable, section_heading, tone_pair};
use ade_core::gui::inventory::LifecycleAction;
use ade_core::gui::views::{ActionButton, Card, InspectorModel, Pair, ProviderAction, Tone};
use rune::{col, row, El, ScrollSpec, Tx};

pub fn inspector(p: &Palette, id: &str, model: &InspectorModel) -> El {
    let mut body = col()
        .w_full()
        .gap(theme::S12)
        .child(header(p, model))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(theme::S6)
                .children(model.actions.iter().map(|b| action_pill(p, id, b))),
        );
    if let Some(guidance) = &model.guidance {
        body = body.child(para(guidance, theme::regular(theme::SIZE_CAPTION), p.muted));
    }
    body = body.children(model.cards.iter().map(|c| info_card(p, c)));
    if !model.issues.is_empty() {
        body = body
            .child(section_heading(p, "Issues"))
            .children(model.issues.iter().map(|issue| {
                let (_, ink) = tone_pair(p, issue.tone);
                // Three lines, not one wrapped row, so a fix never starts mid-sentence.
                col()
                    .w_full()
                    .gap(theme::S2)
                    .child(fixed(
                        &issue.level_label,
                        theme::semibold(theme::SIZE_CAPTION),
                        ink,
                    ))
                    .child(para(
                        &issue.message,
                        theme::regular(theme::SIZE_BODY),
                        p.text,
                    ))
                    .children(
                        issue
                            .remediation
                            .iter()
                            .map(|fix| para(fix, theme::regular(theme::SIZE_CAPTION), p.muted)),
                    )
            }));
    }
    col()
        .key(format!("inspector-{id}"))
        .role("region")
        .label("Inspector")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(body)
}

fn header(p: &Palette, model: &InspectorModel) -> El {
    let mut words = col().grow(1.0).shrink().min_w(0.0).gap(theme::S2).child(
        line(&model.title, theme::semibold(theme::SIZE_TITLE), p.text)
            .key("inspector-title")
            .role("heading")
            .help_when_truncated(&model.title),
    );
    if let Some(version) = &model.version {
        words = words.child(para(version, theme::regular(theme::SIZE_BODY), p.muted));
    }
    col()
        .w_full()
        .gap(theme::S6)
        .child(
            row()
                .w_full()
                .gap(theme::S12)
                .items_center()
                .child(state_tile(p, model.state, 40.0))
                .child(words),
        )
        .child(para(
            &model.description,
            theme::regular(theme::SIZE_BODY),
            p.muted,
        ))
}

/// Uninstall goes through the confirmation that states its coverage cost; the rest start at once.
fn run(m: &mut Model, id: &str, action: ProviderAction) {
    let id = id.to_string();
    match action {
        ProviderAction::Lifecycle(LifecycleAction::Uninstall) => {
            m.local.confirm = Some((id, LifecycleAction::Uninstall));
        }
        ProviderAction::Lifecycle(action) => m.emit(EngineCmd::StartAction { id, action }),
        ProviderAction::Enable => m.emit(EngineCmd::SetCapabilityEnabled { id, enabled: true }),
        ProviderAction::Disable => m.emit(EngineCmd::SetCapabilityEnabled { id, enabled: false }),
    }
}

fn action_pill(p: &Palette, id: &str, b: &ActionButton) -> El {
    let ax = format!("{} provider", b.label);
    let (id, action) = (id.to_string(), b.action);
    let act = move |m: &mut Model, _: &mut Tx| run(m, &id, action);
    if !b.destructive {
        return button(p, &b.label, &ax, None, b.enabled, act);
    }
    let (fill, ink) = tone_pair(p, Tone::Err);
    let ink = if b.enabled { ink } else { p.disabled_text };
    let e = row()
        .h(26.0)
        .px(theme::S12)
        .items_center()
        .fill(fill)
        .hover_fill(theme::blend_over(fill, p.fill_hover_lift))
        .child(fixed(&b.label, theme::regular(theme::SIZE_BODY), ink));
    pressable(e, p, &ax, theme::RADIUS_CONTROL, b.enabled, act)
}

/// Label over value, two to a row while both fit. Half a row is each pair's starting width, so a
/// long value wraps onto a row of its own rather than breaking mid-token.
fn info_card(p: &Palette, card: &Card) -> El {
    let pairs = row()
        .w_full()
        .flex_wrap()
        .gap(theme::S12)
        .px(theme::S16)
        .py(theme::S12)
        .radius(theme::RADIUS_CONTAINER)
        .fill(p.panel)
        .children(card.pairs.iter().map(|pair| info_pair(p, pair)));
    col()
        .w_full()
        .gap(theme::S6)
        .children(card.title.iter().map(|title| section_heading(p, title)))
        .child(pairs)
}

/// Characters of body text that fit half the narrowest inspector's card.
const HALF_ROW_CHARS: usize = 15;

fn info_pair(p: &Palette, pair: &Pair) -> El {
    let body = theme::regular(theme::SIZE_BODY);
    let value = if pair.link {
        let target = pair.value.clone();
        let e = row()
            .max_w_full()
            .child(line(&pair.value, body, p.info).help_when_truncated(&pair.value));
        pressable(
            e,
            p,
            &format!("Open {}", pair.label),
            3.0,
            true,
            move |m: &mut Model, tx| {
                if tx.open_url(&target).is_err() {
                    m.snapshot.toast = Some(format!("Could not open {target}"));
                }
            },
        )
        .role("link")
    } else {
        para(&pair.value, body, p.text).selectable(true)
    };
    let e = col()
        .gap(theme::S2)
        .child(fixed(
            &pair.label,
            theme::regular(theme::SIZE_CAPTION),
            p.muted,
        ))
        .child(value);
    if pair.value.chars().count() <= HALF_ROW_CHARS {
        e.flex_basis_frac(0.45).min_w(0.0)
    } else {
        e.w_full()
    }
}
