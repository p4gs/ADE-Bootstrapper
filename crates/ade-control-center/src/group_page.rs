//! One capability's page: its providers on the left, the selected one's inspector on the right,
//! and the console drawer below both while there is a job to show.

use crate::app::Model;
use crate::capability_page::{insights_block, stats_strip};
use crate::console::{console, CONSOLE_HEIGHT};
use crate::inspector::inspector;
use crate::provider_list::provider_list;
use crate::theme::{self, Palette};
use crate::ui::{fixed, hairline};
use ade_core::gui::insights::Insight;
use ade_core::gui::inventory::CapabilityGroup;
use ade_core::gui::verdict::HealthVerdict;
use ade_core::gui::views::{console_model, inspector_model, provider_list_model};
use rune::{col, el, row, El};
use rune_kit_core::Kit;

pub fn inspector_width(content_width: f32) -> f32 {
    (content_width * 0.42).clamp(300.0, 380.0)
}

pub fn console_height(page_height: f32) -> f32 {
    CONSOLE_HEIGHT.min(page_height * 0.38).max(120.0)
}

pub fn group_page(
    p: &Palette,
    k: &Kit,
    m: &Model,
    (width, height): (f32, f32),
    group: &CapabilityGroup,
    verdict: &HealthVerdict,
    layer: &mut Vec<El>,
) -> El {
    let (s, local) = (&m.snapshot, &m.local);
    // The selection must belong to this group; otherwise the first provider is shown, so the
    // inspector is never empty while the list has rows.
    let mut in_group = s
        .capabilities
        .iter()
        .filter(|cap| cap.capability == group.id);
    let selected = in_group
        .clone()
        .find(|cap| local.selected_provider.as_deref() == Some(cap.id.as_str()))
        .or_else(|| in_group.next());
    let list = provider_list_model(
        group,
        &s.capabilities,
        verdict,
        local.filter,
        selected.map(|cap| cap.id.as_str()),
        &local.query.text,
    );
    let insights: Vec<&Insight> = s
        .insights
        .iter()
        .filter(|insight| {
            insight.group_id == group.id && !s.dismissed_insights.contains(&insight.id)
        })
        .collect();

    let left = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .px(theme::S16)
        .children(stats_strip(
            p,
            s.group_stats.get(group.id),
            s.last_detection_at.map(|at| at.elapsed()),
        ))
        .children(insights_block(p, &insights))
        .child(provider_list(p, k, &list));
    let right = match selected {
        Some(cap) => inspector(
            p,
            &cap.id,
            &inspector_model(cap, m.busy().contains(cap.id.as_str())),
        ),
        None => col().w_full().pt(theme::S24).items_center().child(fixed(
            "Select a provider",
            theme::regular(theme::SIZE_BODY),
            p.muted,
        )),
    };
    let panes = row()
        .w_full()
        .pt(theme::S12)
        .grow(1.0)
        .min_h(0.0)
        .items_stretch()
        .child(left)
        .child(el().w(1.0).h_full().fill(p.hairline))
        .child(
            col()
                .w(inspector_width(width))
                .h_full()
                .min_h(0.0)
                .px(theme::S20)
                .child(right),
        );
    let mut page = col().w_full().grow(1.0).min_h(0.0).child(panes);
    if !local.console_hidden && !s.jobs.is_empty() {
        let model = console_model(&s.jobs, local.console_tab.as_deref());
        page = page.child(hairline(p)).child(
            col()
                .w_full()
                .h(console_height(height))
                .fill(p.panel)
                .child(console(p, &model, width, local.console_menu, layer)),
        );
    }
    page
}
