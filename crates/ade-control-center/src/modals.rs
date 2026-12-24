//! The two dialogs: confirm a removal (stating what it costs in coverage), and preview a bulk
//! install. Rune's kit supplies the scrim, focus trap, Escape and click-outside behaviour.

use crate::app::{EngineCmd, Model};
use crate::overview::plural;
use crate::theme::{self, Palette};
use crate::ui::{button, capitalize, fixed, ghost, hairline, line, para};
use ade_core::gui::inventory::{get_capability, CapabilityStatus, LifecycleAction};
use ade_core::gui::verdict::{bulk_install_candidates, removal_consequence, BulkCandidate};
use rune::{col, row, El, ScrollSpec};
use rune_kit_core::{Checkbox, Dialog, Kit};
use std::collections::HashSet;

const LIST_MAX_HEIGHT: f32 = 360.0;

/// Everything the preview can install, checked by default.
pub fn default_selection(candidates: &[BulkCandidate]) -> HashSet<String> {
    candidates
        .iter()
        .filter(|c| c.automatable())
        .map(|c| c.capability_id.clone())
        .collect()
}

/// What confirming installs: checked AND automatable, in the order shown.
pub fn confirmed_ids(candidates: &[BulkCandidate], selected: &HashSet<String>) -> Vec<String> {
    candidates
        .iter()
        .filter(|c| c.automatable() && selected.contains(&c.capability_id))
        .map(|c| c.capability_id.clone())
        .collect()
}

fn footer() -> El {
    row().w_full().gap(theme::S8).items_center().justify_end()
}

pub fn confirm_modal(
    p: &Palette,
    k: &Kit,
    capabilities: &[CapabilityStatus],
    id: &str,
    action: LifecycleAction,
    layer: &mut Vec<El>,
) {
    let name = capabilities
        .iter()
        .find(|cap| cap.id == id)
        .map(|cap| cap.name.clone())
        .or_else(|| get_capability(id).map(|def| def.name.to_string()))
        .unwrap_or_else(|| id.to_string());
    let title = format!("{} {name}", capitalize(action));
    // Only removal has a coverage consequence to state; anything else gets no invented body.
    let consequence = match action {
        LifecycleAction::Uninstall => removal_consequence(capabilities, id),
        _ => String::new(),
    };
    let target = id.to_string();
    let actions = footer()
        .child(ghost(
            p,
            "Cancel",
            &format!("Cancel {} {id}", action.as_str()),
            p.muted,
            true,
            |m, _| {
                m.local.confirm = None;
            },
        ))
        .child(button(
            p,
            &title,
            &format!("Confirm {} {id}", action.as_str()),
            Some(p.err),
            true,
            move |m, _| {
                m.local.confirm = None;
                m.emit(EngineCmd::StartAction {
                    id: target.clone(),
                    action,
                });
            },
        ));
    let mut dialog = Dialog::alert("confirm-modal", title.clone())
        .open(true)
        .width(theme::MODAL_CONFIRM_WIDTH)
        .fit()
        .body_padded(true)
        .close_button(false)
        .click_outside(true)
        .on_close(|m: &mut Model| m.local.confirm = None)
        .footer(actions);
    if !consequence.is_empty() {
        dialog = dialog.child(para(consequence, theme::regular(theme::SIZE_BODY), p.muted));
    }
    dialog.build(k, layer);
}

pub fn bulk_modal(
    p: &Palette,
    k: &Kit,
    capabilities: &[CapabilityStatus],
    selected: &HashSet<String>,
    layer: &mut Vec<El>,
) {
    let candidates = bulk_install_candidates(capabilities);
    let total = candidates.iter().filter(|c| c.automatable()).count();
    let chosen = confirmed_ids(&candidates, selected).len();
    let mut list = col().w_full();
    for (index, candidate) in candidates.iter().enumerate() {
        if index > 0 {
            list = list.child(hairline(p));
        }
        list = list.child(bulk_row(p, k, candidate, selected));
    }
    let actions = footer()
        .child(
            fixed(
                format!("{chosen} selected"),
                theme::regular(theme::SIZE_CAPTION),
                p.muted,
            )
            .key("bulk-count"),
        )
        .child(crate::ui::spacer())
        .child(ghost(
            p,
            "Cancel",
            "Cancel bulk install",
            p.muted,
            true,
            |m, _| m.local.bulk_selected = None,
        ))
        .child(button(
            p,
            &format!("Install {chosen} {}", plural(chosen, "tool", "tools")),
            "Confirm bulk install",
            Some(p.accent),
            chosen > 0,
            |m, _| {
                let Some(selected) = m.local.bulk_selected.take() else {
                    return;
                };
                for id in confirmed_ids(
                    &bulk_install_candidates(&m.snapshot.capabilities),
                    &selected,
                ) {
                    m.emit(EngineCmd::StartAction {
                        id,
                        action: LifecycleAction::Install,
                    });
                }
            },
        ));
    Dialog::new(
        "bulk-modal",
        format!("Install {total} {}", plural(total, "tool", "tools")),
    )
    .open(true)
    .width(theme::MODAL_LIST_WIDTH)
    .fit()
    .body_padded(true)
    .close_button(false)
    .click_outside(true)
    .on_close(|m: &mut Model| m.local.bulk_selected = None)
    .child(
        col()
            .key("bulk-list")
            .w_full()
            .max_h(LIST_MAX_HEIGHT)
            .scroll(ScrollSpec::default())
            .child(list),
    )
    .footer(actions)
    .build(k, layer);
}

fn bulk_row(p: &Palette, k: &Kit, candidate: &BulkCandidate, selected: &HashSet<String>) -> El {
    let automatable = candidate.automatable();
    let id = candidate.capability_id.clone();
    let check = Checkbox::new(automatable && selected.contains(&id))
        .label(format!("Select {id}"))
        .hide_label()
        .aria_disabled(!automatable)
        .on_toggle(move |m: &mut Model| {
            if let Some(selected) = &mut m.local.bulk_selected {
                crate::app::toggle_key(selected, id.clone());
            }
        })
        .build(k)
        .key(format!("Select {}", candidate.capability_id));
    let (ink, caption) = match &candidate.command {
        Some(command) => (
            p.text,
            line(command, theme::mono(theme::SIZE_CAPTION), p.muted),
        ),
        None => (
            p.disabled_text,
            line(
                "manual install",
                theme::regular(theme::SIZE_CAPTION),
                p.disabled_text,
            ),
        ),
    };
    row()
        .w_full()
        .h(theme::ROW_HEIGHT)
        .gap(theme::S8)
        .items_center()
        .child(check)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(theme::S2)
                .child(line(
                    &candidate.name,
                    theme::semibold(theme::SIZE_BODY),
                    ink,
                ))
                .child(caption),
        )
        .child(fixed(
            &candidate.group_name,
            theme::regular(theme::SIZE_CAPTION),
            p.muted,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, command: Option<&str>) -> BulkCandidate {
        BulkCandidate {
            capability_id: id.to_string(),
            name: id.to_string(),
            group_name: "Group".to_string(),
            command: command.map(String::from),
        }
    }

    /// The selection-state contract, pure: automatable candidates start
    /// selected, manual ones never enter, and a confirm returns exactly the
    /// selected ∩ automatable set in candidate order.
    #[test]
    fn selection_state_admits_only_automatable_candidates() {
        let candidates = vec![
            candidate("gitleaks", Some("brew install gitleaks")),
            candidate("ocean", None),
            candidate("nono", Some("brew install nono")),
        ];
        let selection = default_selection(&candidates);
        assert_eq!(
            selection,
            HashSet::from(["gitleaks".to_string(), "nono".to_string()]),
            "manual candidates start (and stay) unselected"
        );
        assert_eq!(
            confirmed_ids(&candidates, &selection),
            vec!["gitleaks".to_string(), "nono".to_string()]
        );

        // Deselecting one narrows the confirm to what remains.
        let mut narrowed = selection.clone();
        narrowed.remove("gitleaks");
        assert_eq!(
            confirmed_ids(&candidates, &narrowed),
            vec!["nono".to_string()]
        );

        // A manual id in the set (impossible via the UI, but the writer is
        // the last line of defence) never reaches the confirm; neither does a
        // stale id whose candidate has disappeared.
        let mut poisoned = selection;
        poisoned.insert("ocean".to_string());
        poisoned.insert("no-longer-missing".to_string());
        assert_eq!(
            confirmed_ids(&candidates, &poisoned),
            vec!["gitleaks".to_string(), "nono".to_string()]
        );
        assert!(confirmed_ids(&candidates, &HashSet::new()).is_empty());
    }
}
