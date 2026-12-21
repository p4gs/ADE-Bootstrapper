//! The top of a capability's page: the facts strip and this group's insights. An absent fact
//! renders nothing; it is never filled in.

use crate::data::GroupStats;
use crate::nav::freshness_caption;
use crate::overview::{insight_row, plural};
use crate::theme::{self, Palette};
use crate::ui::{card, fixed, hairline, para, section_heading};
use ade_core::gui::insights::Insight;
use rune::{col, row, El};
use std::time::Duration;

/// The insights about this group, or nothing.
pub fn insights_block(p: &Palette, insights: &[&Insight]) -> Option<El> {
    if insights.is_empty() {
        return None;
    }
    let mut body = card(p, None, theme::S4);
    for (index, insight) in insights.iter().enumerate() {
        if index > 0 {
            body = body.child(hairline(p));
        }
        body = body.child(insight_row(p, insight, false));
    }
    Some(
        col()
            .w_full()
            .gap(theme::S4)
            .pb(theme::S12)
            .child(section_heading(p, "Insights"))
            .child(body),
    )
}

struct StatTile {
    label: &'static str,
    value: String,
    detail: Option<String>,
}

fn stat_tiles(stats: Option<&GroupStats>, checked_ago: Option<Duration>) -> Vec<StatTile> {
    let mut tiles: Vec<StatTile> = Vec::new();

    if let Some(ago) = checked_ago {
        tiles.push(StatTile {
            label: "DETECTION",
            value: freshness_caption(ago),
            detail: None,
        });
    }

    if let Some(stats) = stats {
        if let Some(job) = &stats.last_job {
            tiles.push(StatTile {
                label: "LAST TOUCHED",
                value: format_days_ago(job.days_ago),
                detail: Some(format!(
                    "{} {} {}",
                    job.capability_name,
                    job.action,
                    if job.failed {
                        format!(
                            "failed{}",
                            job.exit_code
                                .map(|code| format!(" (exit {code})"))
                                .unwrap_or_default()
                        )
                    } else {
                        "ok".to_string()
                    }
                )),
            });
        }
        if let Some(coverage) = &stats.project_coverage {
            tiles.push(StatTile {
                label: "PROJECT COVERAGE",
                value: format!("{} of {}", coverage.covered, coverage.inspected),
                detail: Some("inspected registered projects".to_string()),
            });
        }
        if let Some(gain) = &stats.token_gain {
            tiles.push(StatTile {
                label: "TOKENS SAVED",
                value: format_count(gain.tokens_saved),
                detail: Some(format!(
                    "{:.1}% avg reduction across {} commands",
                    gain.avg_savings_pct, gain.total_commands
                )),
            });
        }
        if let Some(age) = &stats.osv_db_age {
            tiles.push(StatTile {
                label: "OSV DATABASE",
                value: format_days_ago(age.days_old),
                detail: Some(format!(
                    "{} ecosystem {} cached",
                    age.ecosystems,
                    plural(age.ecosystems, "archive", "archives")
                )),
            });
        }
        if let Some(days) = stats.index_staleness_days {
            tiles.push(StatTile {
                label: "SEMANTIC INDEX",
                value: if days <= 0 {
                    "up to date".to_string()
                } else {
                    format!("{days} behind HEAD")
                },
                detail: Some("most-stale registered project".to_string()),
            });
        }
        if let Some(millis) = stats.hook_latency_millis {
            tiles.push(StatTile {
                label: "HOOK LATENCY",
                value: format!("{millis} ms"),
                detail: Some("slowest measured real run this session".to_string()),
            });
        }
        if !stats.harness_surfaces.is_empty() {
            let covered = stats.harness_surfaces.iter().filter(|s| s.covered).count();
            tiles.push(StatTile {
                label: "RULESET SURFACES",
                value: format!("{} of {}", covered, stats.harness_surfaces.len()),
                detail: Some("harnesses with CodeGuard installed".to_string()),
            });
        }
        if let Some(catches) = &stats.secrets_catches {
            tiles.push(StatTile {
                label: "SECRETS CAUGHT",
                value: format!(
                    "{} {}",
                    catches.blocked,
                    plural(catches.blocked as usize, "commit", "commits")
                ),
                detail: Some(format!(
                    "{} verified {} across {} {}",
                    catches.findings,
                    plural(catches.findings as usize, "finding", "findings"),
                    catches.scans,
                    plural(catches.scans as usize, "scan", "scans")
                )),
            });
        }
        if let Some(hardened) = &stats.hardened_repos {
            tiles.push(StatTile {
                label: "SIGNED COMMITS",
                value: format!("{} of {}", hardened.hardened, hardened.total),
                detail: Some("registered projects with commit signing on".to_string()),
            });
        }
    }

    tiles
}

const STAT_TILE_WIDTH: f32 = 168.0;

/// The facts strip, or nothing when no fact is known.
pub fn stats_strip(
    p: &Palette,
    stats: Option<&GroupStats>,
    checked_ago: Option<Duration>,
) -> Option<El> {
    let tiles = stat_tiles(stats, checked_ago);
    if tiles.is_empty() {
        return None;
    }
    let strip = row()
        .w_full()
        .flex_wrap()
        .gap(theme::S16)
        .children(tiles.into_iter().map(|tile| stat_tile(p, tile)));
    Some(
        col()
            .w_full()
            .pb(theme::S12)
            .child(card(p, None, theme::S12).child(strip)),
    )
}

fn stat_tile(p: &Palette, tile: StatTile) -> El {
    col()
        .w(STAT_TILE_WIDTH)
        .gap(theme::S2)
        .child(fixed(
            tile.label,
            theme::regular(10.0).tracking(0.8),
            p.faint_text,
        ))
        .child(para(
            tile.value,
            theme::semibold(theme::SIZE_SECTION),
            p.text,
        ))
        .children(
            tile.detail
                .map(|detail| para(detail, theme::regular(theme::SIZE_CAPTION), p.muted)),
        )
}

fn format_days_ago(days: u64) -> String {
    match days {
        0 => "today".to_string(),
        1 => "1 day ago".to_string(),
        n => format!("{n} days ago"),
    }
}

/// A large integer with a K/M/B suffix at one decimal place — `rtk`'s own
/// token counts run into the hundreds of millions, and nine raw digits reads
/// as noise next to the other tiles' short values.
fn format_count(n: u64) -> String {
    const BILLION: f64 = 1_000_000_000.0;
    const MILLION: f64 = 1_000_000.0;
    const THOUSAND: f64 = 1_000.0;
    let value = n as f64;
    if value >= BILLION {
        format!("{:.1}B", value / BILLION)
    } else if value >= MILLION {
        format!("{:.1}M", value / MILLION)
    } else if value >= THOUSAND {
        format!("{:.1}K", value / THOUSAND)
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_days_ago_reads_naturally_at_the_small_values_that_actually_occur() {
        assert_eq!(format_days_ago(0), "today");
        assert_eq!(format_days_ago(1), "1 day ago");
        assert_eq!(format_days_ago(2), "2 days ago");
        assert_eq!(format_days_ago(90), "90 days ago");
    }

    #[test]
    fn format_count_uses_the_shortest_suffix_that_reads_cleanly() {
        assert_eq!(format_count(42), "42");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(1_500), "1.5K");
        assert_eq!(format_count(2_400_000), "2.4M");
        assert_eq!(format_count(310_350_059), "310.4M");
        assert_eq!(format_count(1_200_000_000), "1.2B");
    }

    #[test]
    fn stats_strip_draws_nothing_when_every_fact_is_absent() {
        assert!(stats_strip(&crate::theme::palette(true), None, None).is_none());
    }
}
