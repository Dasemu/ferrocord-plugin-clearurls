//! `/clearurls test <url>`: the text of the toast.

use crate::clean::{Config, clean_text};

/// The host truncates toasts at 200 characters; do it ourselves, cleanly.
const TOAST_MAX: usize = 200;

pub fn reply(args: &str, cfg: &Config) -> String {
    let args = args.trim();
    let (sub, rest) = args.split_once(char::is_whitespace).unwrap_or((args, ""));
    if !sub.eq_ignore_ascii_case("test") || rest.trim().is_empty() {
        return "Usage: /clearurls test <url>".to_owned();
    }
    let rest = rest.trim();
    let mut test_cfg = cfg.clone();
    // The test shows what a link looks like; `<...>` / code rules do not apply.
    test_cfg.clean_protected = true;
    let msg = match clean_text(rest, &test_cfg) {
        Some(cleaned) => format!("Cleaned: {cleaned}"),
        None if !has_link(rest) => "No http(s) link found.".to_owned(),
        None => format!("Nothing to remove: {rest}"),
    };
    truncate(&msg, TOAST_MAX)
}

fn has_link(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    l.contains("http://") || l.contains("https://")
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let mut t: String = s.chars().take(max - 1).collect();
    t.push('…');
    t
}
