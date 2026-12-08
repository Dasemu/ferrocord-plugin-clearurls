//! Pure link cleaning: no host calls, unit-tested on the host.

use crate::rules::{self, RULES, domain_matches};

/// User configuration (settings), parsed once per call.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// Extra names to strip everywhere (lowercase; a trailing `*` is a prefix).
    pub extra: Vec<String>,
    /// Domains never touched (lowercase, subdomains included).
    pub allow: Vec<String>,
    /// Also clean links inside code spans, code blocks and `<...>`.
    pub clean_protected: bool,
}

impl Config {
    pub fn new(extra: &str, allow: &str, clean_protected: bool) -> Self {
        Self {
            extra: split_list(extra),
            allow: split_list(allow)
                .into_iter()
                .map(|d| normalize_domain(&d))
                .filter(|d| !d.is_empty())
                .collect(),
            clean_protected,
        }
    }
}

fn split_list(s: &str) -> Vec<String> {
    s.split([',', ';', '\n'])
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Accepts `example.com`, `*.example.com`, `www.example.com/`, `https://example.com`.
fn normalize_domain(d: &str) -> String {
    let d = d
        .strip_prefix("https://")
        .or_else(|| d.strip_prefix("http://"))
        .unwrap_or(d);
    let d = d.split(['/', '?', '#']).next().unwrap_or("");
    let d = d.trim_start_matches("*.").trim_matches('.');
    d.to_owned()
}

fn is_url_end(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '<' | '>' | '`' | '。' | '、' | '，' | '！' | '？' | '」' | '』' | '）' | '”' | '…'
        )
}

fn starts_with_scheme(s: &str) -> bool {
    let b = s.as_bytes();
    let pre = |p: &str| b.len() > p.len() && b[..p.len()].eq_ignore_ascii_case(p.as_bytes());
    pre("http://") || pre("https://")
}

/// Trailing characters that belong to the prose, not to the link.
fn trim_trailing(url: &str) -> &str {
    let mut end = url.len();
    loop {
        let s = &url[..end];
        let Some(c) = s.chars().next_back() else {
            break;
        };
        let drop = match c {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '"' | '*' | '_' | '~' | '|' => true,
            ')' => count(s, '(') < count(s, ')'),
            ']' => count(s, '[') < count(s, ']'),
            '}' => count(s, '{') < count(s, '}'),
            _ => false,
        };
        if !drop {
            break;
        }
        end -= c.len_utf8();
    }
    &url[..end]
}

fn count(s: &str, c: char) -> usize {
    s.chars().filter(|x| *x == c).count()
}

/// Longest message we look at. Discord caps messages at 4000 characters;
/// anything bigger is sent untouched (and never burns the plugin's fuel).
pub const MAX_TEXT_BYTES: usize = 16 * 1024;

/// Links cleaned per message; later ones are sent as typed. Keeps the
/// worst case well inside the transform's fuel budget.
pub const MAX_LINKS: usize = 100;

/// Cleans every eligible link in `text`. `None` when nothing changed.
pub fn clean_text(text: &str, cfg: &Config) -> Option<String> {
    clean_text_counted(text, cfg).map(|(out, _)| out)
}

/// Like [`clean_text`], also returning how many links were changed.
pub fn clean_text_counted(text: &str, cfg: &Config) -> Option<(String, usize)> {
    if text.len() > MAX_TEXT_BYTES {
        return None;
    }
    let mut changed = 0;
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut links = 0;
    while i < text.len() {
        // Copy everything up to the next place a link or a protected
        // region can start.
        let skip = text[i..]
            .find(['`', '<', 'h', 'H'])
            .unwrap_or(text.len() - i);
        out.push_str(&text[i..i + skip]);
        i += skip;
        let Some(c) = text[i..].chars().next() else {
            break;
        };
        let rest = &text[i..];
        // Protected regions are copied verbatim (or scanned when allowed).
        if !cfg.clean_protected
            && let Some(n) = protected_len(rest)
        {
            out.push_str(&rest[..n]);
            i += n;
            continue;
        }
        let boundary = out
            .chars()
            .next_back()
            .is_none_or(|p| !(p.is_alphanumeric() || p == '_'));
        if boundary && links < MAX_LINKS && starts_with_scheme(rest) {
            links += 1;
            let token_end = rest.find(is_url_end).unwrap_or(rest.len());
            let url = trim_trailing(&rest[..token_end]);
            let cleaned = clean_url(url, cfg);
            if cleaned != url {
                changed += 1;
            }
            out.push_str(&cleaned);
            out.push_str(&rest[url.len()..token_end]);
            i += token_end;
            continue;
        }
        out.push(c);
        i += c.len_utf8();
    }
    (out != text).then_some((out, changed))
}

/// Length of a code fence, code span or `<http...>` starting at `rest`.
fn protected_len(rest: &str) -> Option<usize> {
    let first = rest.chars().next()?;
    if first == '`' {
        let n = rest.chars().take_while(|c| *c == '`').count();
        let after = &rest[n..];
        let mut from = 0;
        while let Some(p) = after[from..].find('`') {
            let at = from + p;
            let run = after[at..].chars().take_while(|c| *c == '`').count();
            if run == n {
                return Some(n + at + run);
            }
            from = at + run;
        }
        // Unclosed: a fence swallows the rest, a lone span stays literal.
        return if n >= 3 { Some(rest.len()) } else { Some(n) };
    }
    if first == '<' && starts_with_scheme(&rest[1..]) {
        return rest.find('>').map(|p| p + 1);
    }
    None
}

/// Cleans one link (already trimmed of trailing prose punctuation).
pub fn clean_url(url: &str, cfg: &Config) -> String {
    clean_url_inner(url, cfg).unwrap_or_else(|| url.to_owned())
}

fn clean_url_inner(url: &str, cfg: &Config) -> Option<String> {
    let scheme_end = url.find("://")? + 3;
    let (before_frag, frag) = match url.find('#') {
        Some(p) => (&url[..p], &url[p..]),
        None => (url, ""),
    };
    let (base, query) = match before_frag.find('?') {
        Some(p) => (&before_frag[..p], Some(&before_frag[p + 1..])),
        None => (before_frag, None),
    };
    let after_scheme = &base[scheme_end..];
    let auth_end = after_scheme.find('/').unwrap_or(after_scheme.len());
    let authority = &after_scheme[..auth_end];
    let path = &after_scheme[auth_end..];
    let host = host_of(authority);
    if host.is_empty() || cfg.allow.iter().any(|d| domain_matches(&host, d)) {
        return None;
    }

    let active: Vec<&rules::Rule> = RULES
        .iter()
        .filter(|r| r.hosts.matches(&host) && r.path.matches(path))
        .collect();

    // Path: `/ref=...` segments.
    let mut changed = false;
    let mut new_path = path.to_owned();
    if active.iter().any(|r| r.strip_ref_segment) {
        let segs: Vec<&str> = path.split('/').collect();
        let kept: Vec<&str> = segs
            .iter()
            .copied()
            .enumerate()
            .filter(|(i, s)| !(*i > 0 && s.len() > 4 && s[..4].eq_ignore_ascii_case("ref=")))
            .map(|(_, s)| s)
            .collect();
        if kept.len() != segs.len() {
            changed = true;
            new_path = kept.join("/");
        }
    }

    // Query.
    let mut new_query = None;
    if let Some(q) = query {
        let mut kept: Vec<&str> = Vec::new();
        for seg in q.split('&') {
            if is_tracking(seg, &active, cfg) {
                changed = true;
            } else {
                kept.push(seg);
            }
        }
        new_query = Some(kept.join("&"));
    }
    if !changed {
        return None;
    }
    let mut out = String::with_capacity(url.len());
    out.push_str(&url[..scheme_end]);
    out.push_str(authority);
    out.push_str(&new_path);
    if let Some(q) = new_query.filter(|q| !q.is_empty()) {
        out.push('?');
        out.push_str(&q);
    }
    out.push_str(frag);
    Some(out)
}

fn is_tracking(seg: &str, active: &[&rules::Rule], cfg: &Config) -> bool {
    let (raw_name, raw_val) = match seg.split_once('=') {
        Some((n, v)) => (n, Some(v)),
        None => (seg, None),
    };
    if raw_name.is_empty() {
        return false;
    }
    let name = percent_decode_lower(raw_name);
    let value = raw_val.map(percent_decode_lower);
    let v = value.as_deref();
    if active
        .iter()
        .any(|r| r.params.iter().any(|p| p.matches(&name, v)))
    {
        return true;
    }
    cfg.extra.iter().any(|e| match e.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => name == *e,
    })
}

/// Lowercased host without userinfo and port.
fn host_of(authority: &str) -> String {
    let a = authority.rsplit('@').next().unwrap_or(authority);
    let host = if a.starts_with('[') {
        a.split(']').next().unwrap_or(a)
    } else {
        match a.rsplit_once(':') {
            Some((h, port)) if port.bytes().all(|b| b.is_ascii_digit()) => h,
            _ => a,
        }
    };
    host.trim_end_matches('.').to_lowercase()
}

/// Decodes `%XX` (UTF-8, lossy) and lowercases: parameter names such as
/// `utm%5Fsource` still match.
fn percent_decode_lower(s: &str) -> String {
    if !s.contains('%') {
        return s.to_lowercase();
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_lowercase()
}

fn hex(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}
