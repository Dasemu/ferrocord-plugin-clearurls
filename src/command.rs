//! `/clearurls test <url>`: the text of the toast, in the app's language.

use crate::clean::{Config, clean_text};

/// The host truncates toasts at 200 characters; do it ourselves, cleanly.
const TOAST_MAX: usize = 200;

/// UI language of the host (`LoadInfo.locale`); English unless it says `es`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Es,
}

impl Lang {
    pub fn from_locale(locale: &str) -> Self {
        let l = locale.trim().to_ascii_lowercase();
        if l == "es" || l.starts_with("es-") || l.starts_with("es_") {
            Lang::Es
        } else {
            Lang::En
        }
    }
}

/// "2 links cleaned" / "2 enlaces limpiados" (the send notice, <= 100 chars).
pub fn notice(n: usize, lang: Lang) -> String {
    match (lang, n) {
        (Lang::En, 1) => "1 link cleaned".to_owned(),
        (Lang::En, n) => format!("{n} links cleaned"),
        (Lang::Es, 1) => "1 enlace limpiado".to_owned(),
        (Lang::Es, n) => format!("{n} enlaces limpiados"),
    }
}

pub fn reply(args: &str, cfg: &Config, lang: Lang) -> String {
    let args = args.trim();
    let (sub, rest) = args.split_once(char::is_whitespace).unwrap_or((args, ""));
    if !sub.eq_ignore_ascii_case("test") || rest.trim().is_empty() {
        return match lang {
            Lang::En => "Usage: /clearurls test <url>",
            Lang::Es => "Uso: /clearurls test <url>",
        }
        .to_owned();
    }
    let rest = rest.trim();
    let mut test_cfg = cfg.clone();
    // The test shows what a link looks like; `<...>` / code rules do not apply.
    test_cfg.clean_protected = true;
    let msg = match clean_text(rest, &test_cfg) {
        Some(cleaned) => match lang {
            Lang::En => format!("Cleaned: {cleaned}"),
            Lang::Es => format!("Limpio: {cleaned}"),
        },
        None if !has_link(rest) => match lang {
            Lang::En => "No http(s) link found.".to_owned(),
            Lang::Es => "No se encontró ningún enlace http(s).".to_owned(),
        },
        None => match lang {
            Lang::En => format!("Nothing to remove: {rest}"),
            Lang::Es => format!("Nada que quitar: {rest}"),
        },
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
