//! Activity: every lifecycle job this window has seen, newest facts first, with the exact command
//! log one press away.

use crate::app::{toggle_key, Model};
use crate::overview::plural;
use crate::theme::{self, Palette};
use crate::ui::{card, chip, fixed, line, para, pressable, spacer, spinner, status_dot, Dot};
use ade_core::gui::jobs::{parse_utc_seconds, Job, JobStatus};
use rune::{col, row, El, ScrollSpec};
use rune_kit_core::Kit;
use std::collections::HashSet;
use std::time::Duration;

const LOG_TAIL_LINES: usize = 200;
const LOG_MAX_HEIGHT: f32 = 220.0;

/// The end of the log, which is where the outcome is.
fn log_tail(log: &[String]) -> &[String] {
    &log[log.len().saturating_sub(LOG_TAIL_LINES)..]
}

/// Commands run: the job runner echoes each as a `$ ` line.
fn command_count(log: &[String]) -> usize {
    log.iter().filter(|line| line.starts_with("$ ")).count()
}

/// Coarse buckets for the first day, then the clock time: "31h ago" answers nothing.
fn job_age_caption(age: Duration, epoch_seconds: u64) -> String {
    let secs = age.as_secs();
    match secs {
        0..=4 => "just now".to_string(),
        5..=59 => format!("{secs}s ago"),
        60..=3599 => format!("{}m ago", secs / 60),
        3600..=86_399 => format!("{}h ago", secs / 3600),
        _ => {
            let of_day = epoch_seconds % 86_400;
            format!("{:02}:{:02} UTC", of_day / 3600, (of_day % 3600) / 60)
        }
    }
}

/// A stamp that does not parse is shown as it is, never guessed at.
fn started_at_caption(started_at: &str) -> String {
    let Some(epoch_seconds) = parse_utc_seconds(started_at) else {
        return started_at.to_string();
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    job_age_caption(
        Duration::from_secs(now.saturating_sub(epoch_seconds)),
        epoch_seconds,
    )
}

pub fn activity_view(p: &Palette, k: &Kit, jobs: &[Job], expanded: &HashSet<String>) -> El {
    if jobs.is_empty() {
        return para(
            "No jobs yet — install/update/uninstall actions appear here.",
            theme::regular(theme::SIZE_BODY),
            p.muted,
        );
    }
    col().w_full().gap(theme::S8).children(
        jobs.iter()
            .map(|job| job_card(p, k, job, expanded.contains(&format!("job-{}", job.id)))),
    )
}

fn job_card(p: &Palette, k: &Kit, job: &Job, expanded: bool) -> El {
    // Only a failure is tinted: success stays quiet, and a running job does not flash at you.
    let (dot, tint) = match job.status {
        JobStatus::Ok => (Dot::Ok, None),
        JobStatus::Running => (Dot::Warn, None),
        JobStatus::Error => (Dot::Err, Some(p.tint_err)),
    };
    let status = match job.status {
        JobStatus::Running => row()
            .gap(theme::S6)
            .items_center()
            .child(spinner(k, theme::SIZE_BODY, p.muted))
            .child(fixed(
                "running",
                theme::regular(theme::SIZE_CAPTION),
                p.warn,
            )),
        JobStatus::Ok => chip("ok", p.ok),
        JobStatus::Error => chip(
            &format!("error (exit {})", job.exit_code.unwrap_or(-1)),
            p.err,
        ),
    };
    let head = row()
        .w_full()
        .gap(theme::S8)
        .items_center()
        .child(status_dot(p, dot))
        .child(line(
            &job.capability_id,
            theme::semibold(theme::SIZE_BODY),
            p.text,
        ))
        .child(fixed(
            &job.action,
            theme::regular(theme::SIZE_CAPTION),
            p.muted,
        ))
        .child(status)
        .child(spacer())
        .child(fixed(
            started_at_caption(&job.started_at),
            theme::regular(theme::SIZE_CAPTION),
            p.faint_text,
        ));
    let key = format!("job-{}", job.id);
    let words = format!(
        "{} log ({} lines)",
        if expanded { "Hide" } else { "Show" },
        job.log.len()
    );
    let toggle = row()
        .px(theme::S4)
        .py(theme::S2)
        .self_start()
        .hover_fill(p.row_hover)
        .child(fixed(words, theme::regular(theme::SIZE_CAPTION), p.muted));
    let toggle = pressable(
        toggle,
        p,
        &format!("Log {}", job.id),
        theme::RADIUS_CONTROL,
        true,
        move |m: &mut Model, _| {
            toggle_key(&mut m.local.expanded_jobs, key.clone());
        },
    )
    .expanded(expanded);
    let mut card = card(p, tint, theme::S12)
        .gap(theme::S6)
        .child(head)
        .child(toggle);
    if expanded {
        card = card.child(log_panel(p, k, job));
    }
    card
}

/// The command log, verbatim, on a sunken surface.
fn log_panel(p: &Palette, k: &Kit, job: &Job) -> El {
    let header = if job.status == JobStatus::Running {
        spinner(k, theme::SIZE_CAPTION, p.muted)
    } else {
        let commands = command_count(&job.log);
        let mut words = format!("{commands} {}", plural(commands, "command", "commands"));
        // No recorded exit code means none is stated.
        if let Some(code) = job.exit_code {
            words.push_str(&format!(" · exit {code}"));
        }
        fixed(words, theme::regular(theme::SIZE_CAPTION), p.muted)
    };
    let log = para(
        log_tail(&job.log).join("\n"),
        theme::mono(theme::SIZE_CAPTION),
        p.text,
    )
    .selectable(true);
    col()
        .w_full()
        .padding(theme::S8)
        .gap(theme::S4)
        .radius(theme::RADIUS_CONTAINER)
        .fill(p.inset)
        .child(header)
        .child(
            col()
                .key(format!("log-{}", job.id))
                .w_full()
                .max_h(LOG_MAX_HEIGHT)
                .scroll(ScrollSpec::stick_bottom())
                .child(log),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tail window is pure and bounded: the newest 200 lines, everything
    /// when shorter, and the command count reads only the runner's own
    /// `$ `-prefixed lines.
    #[test]
    fn the_tail_window_and_command_count_are_exact() {
        let log: Vec<String> = (0..350).map(|index| format!("line {index}")).collect();
        let tail = log_tail(&log);
        assert_eq!(tail.len(), LOG_TAIL_LINES);
        assert_eq!(tail.first().map(String::as_str), Some("line 150"));
        assert_eq!(tail.last().map(String::as_str), Some("line 349"));
        let short = vec!["only".to_string()];
        assert_eq!(log_tail(&short), short.as_slice());
        assert!(log_tail(&[]).is_empty());
        assert_eq!(
            command_count(&[
                "$ brew install nono".to_string(),
                "==> output mentioning $ mid-line".to_string(),
                "$ brew link nono".to_string(),
            ]),
            2
        );
        assert_eq!(command_count(&[]), 0);
    }

    /// The bucketing is coarse and honest, same discipline as `nav.rs`'s
    /// `freshness_caption` — and past 24h it falls back to a UTC clock time
    /// instead of growing into "37h ago".
    #[test]
    fn job_age_caption_buckets_coarsely_and_falls_back_to_a_clock_time() {
        assert_eq!(job_age_caption(Duration::from_secs(0), 0), "just now");
        assert_eq!(job_age_caption(Duration::from_secs(4), 0), "just now");
        assert_eq!(job_age_caption(Duration::from_secs(5), 0), "5s ago");
        assert_eq!(job_age_caption(Duration::from_secs(59), 0), "59s ago");
        assert_eq!(job_age_caption(Duration::from_secs(125), 0), "2m ago");
        assert_eq!(
            job_age_caption(Duration::from_secs(2 * 3600 + 60), 0),
            "2h ago"
        );
        // Past 24h: the RELATIVE age no longer drives the text at all — only
        // the ABSOLUTE time-of-day the job started does (9:30 in the day).
        let started_at_930 = 9 * 3600 + 30 * 60;
        assert_eq!(
            job_age_caption(Duration::from_secs(90_000), started_at_930),
            "09:30 UTC"
        );
        assert_eq!(
            job_age_caption(Duration::from_secs(10 * 86_400), started_at_930),
            "09:30 UTC",
            "a job ten days old reads the same as one thirty hours old — both just state the clock time"
        );
    }

    /// The card's real entry point: a value this module wrote round-trips to
    /// its humanized form, and a value it did NOT write (old format,
    /// hand-edited state) shows verbatim rather than vanishing behind a
    /// silent parse failure.
    #[test]
    fn started_at_caption_humanizes_real_timestamps_and_shows_unparseable_ones_verbatim() {
        assert_eq!(started_at_caption("2026-01-15T09:30:00Z"), "09:30 UTC");
        assert_eq!(
            started_at_caption("not a timestamp"),
            "not a timestamp",
            "unparseable input is shown verbatim, never hidden"
        );
    }
}
