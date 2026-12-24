//! How long ago the last detection pass finished, in words.

use std::time::Duration;

pub fn freshness_caption(ago: Duration) -> String {
    let secs = ago.as_secs();
    if secs < 5 {
        "Checked just now".to_string()
    } else if secs < 60 {
        format!("Checked {secs}s ago")
    } else if secs < 3600 {
        format!("Checked {}m ago", secs / 60)
    } else {
        format!("Checked {}h ago", secs / 3600)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freshness_captions_stay_coarse_and_honest() {
        assert_eq!(
            freshness_caption(Duration::from_secs(0)),
            "Checked just now"
        );
        assert_eq!(
            freshness_caption(Duration::from_secs(4)),
            "Checked just now"
        );
        assert_eq!(freshness_caption(Duration::from_secs(5)), "Checked 5s ago");
        assert_eq!(
            freshness_caption(Duration::from_secs(59)),
            "Checked 59s ago"
        );
        assert_eq!(
            freshness_caption(Duration::from_secs(125)),
            "Checked 2m ago"
        );
        assert_eq!(
            freshness_caption(Duration::from_secs(2 * 3600 + 60)),
            "Checked 2h ago"
        );
    }
}
