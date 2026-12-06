//! The built-in rule table. Pure data plus tiny matchers, no I/O.

/// How a parameter name is matched (always case-insensitive).
#[derive(Clone, Copy)]
pub enum Pat {
    /// The whole name.
    Exact(&'static str),
    /// Any name starting with this.
    Prefix(&'static str),
    /// `name=value` pairs only (both compared case-insensitively).
    Pair(&'static str, &'static str),
}

/// Where a rule applies.
#[derive(Clone, Copy)]
pub enum Hosts {
    /// Every link.
    Any,
    /// These domains and their subdomains.
    Domains(&'static [&'static str]),
    /// `<brand>.<tld>` such as amazon.com, amazon.co.uk, smile.amazon.de.
    Brand(&'static str),
}

/// Extra condition on the link path.
#[derive(Clone, Copy)]
pub enum PathCond {
    Any,
    /// The path contains one of these fragments.
    Contains(&'static [&'static str]),
}

pub struct Rule {
    pub hosts: Hosts,
    pub path: PathCond,
    pub params: &'static [Pat],
    /// Also drop `/ref=...` path segments (Amazon).
    pub strip_ref_segment: bool,
}

use Hosts::{Any, Brand, Domains};
use Pat::{Exact, Pair, Prefix};
use PathCond::{Any as AnyPath, Contains};

const YOUTUBE: &[&str] = &["youtube.com", "youtu.be", "youtube-nocookie.com"];
const SPOTIFY: &[&str] = &["spotify.com", "spotify.link"];
const TWITTER: &[&str] = &["x.com", "twitter.com"];

pub const RULES: &[Rule] = &[
    // Generic trackers, any site.
    Rule {
        hosts: Any,
        path: AnyPath,
        params: &[
            Prefix("utm_"),
            Exact("fbclid"),
            Exact("gclid"),
            Exact("gclsrc"),
            Exact("dclid"),
            Exact("gbraid"),
            Exact("wbraid"),
            Exact("msclkid"),
            Exact("twclid"),
            Exact("yclid"),
            Exact("mc_eid"),
            Exact("mc_cid"),
            Exact("igshid"),
            Exact("_hsenc"),
            Exact("_hsmi"),
            Exact("ref_src"),
            Exact("ref_url"),
        ],
        strip_ref_segment: false,
    },
    // YouTube / Spotify share tokens.
    Rule {
        hosts: Domains(YOUTUBE),
        path: AnyPath,
        params: &[Exact("si"), Pair("feature", "share")],
        strip_ref_segment: false,
    },
    Rule {
        hosts: Domains(SPOTIFY),
        path: AnyPath,
        params: &[Exact("si")],
        strip_ref_segment: false,
    },
    // Twitter / X share tokens on status links only.
    Rule {
        hosts: Domains(TWITTER),
        path: Contains(&["/status/", "/statuses/"]),
        params: &[Exact("s"), Exact("t")],
        strip_ref_segment: false,
    },
    // Amazon: tracking that is safe on every page.
    Rule {
        hosts: Brand("amazon"),
        path: AnyPath,
        params: &[
            Exact("ref"),
            Exact("ref_"),
            Prefix("pd_rd_"),
            Prefix("pf_rd_"),
            Exact("linkcode"),
            Exact("linkid"),
            Exact("ascsubtag"),
            Exact("camp"),
            Exact("creative"),
            Exact("creativeasin"),
        ],
        strip_ref_segment: true,
    },
    // Amazon: product pages only (on search pages `keywords` is the query).
    Rule {
        hosts: Brand("amazon"),
        path: Contains(&["/dp/", "/gp/product/", "/gp/aw/d/", "/product/"]),
        params: &[
            Exact("tag"),
            Exact("psc"),
            Exact("content-id"),
            Exact("qid"),
            Exact("sr"),
            Exact("keywords"),
            Exact("crid"),
            Exact("sprefix"),
        ],
        strip_ref_segment: false,
    },
    // TikTok.
    Rule {
        hosts: Domains(&["tiktok.com"]),
        path: AnyPath,
        params: &[
            Exact("_r"),
            Exact("_t"),
            Exact("is_from_webapp"),
            Exact("sender_device"),
            Exact("is_copy_url"),
            Exact("share_app_id"),
        ],
        strip_ref_segment: false,
    },
    // Reddit.
    Rule {
        hosts: Domains(&["reddit.com", "redd.it"]),
        path: AnyPath,
        params: &[
            Exact("share_id"),
            Exact("rdt"),
            Exact("ref"),
            Exact("ref_campaign"),
            Exact("ref_source"),
            Exact("correlation_id"),
            Exact("$deep_link"),
        ],
        strip_ref_segment: false,
    },
    // Instagram.
    Rule {
        hosts: Domains(&["instagram.com"]),
        path: AnyPath,
        params: &[Exact("igsh")],
        strip_ref_segment: false,
    },
    // AliExpress.
    Rule {
        hosts: Brand("aliexpress"),
        path: AnyPath,
        params: &[
            Exact("spm"),
            Exact("scm"),
            Exact("scm_id"),
            Exact("scm-url"),
            Exact("pvid"),
            Exact("gps-id"),
            Prefix("aff_"),
            Prefix("algo_"),
            Exact("aem_p4p_detail"),
            Exact("pdp_ext_f"),
            Exact("pdp_npi"),
            Exact("curpageloguid"),
            Exact("utparam"),
            Exact("ws_ab_test"),
            Exact("btsid"),
            Exact("afsmartredirect"),
        ],
        strip_ref_segment: false,
    },
    // Google search result links.
    Rule {
        hosts: Brand("google"),
        path: Contains(&["/search"]),
        params: &[
            Exact("ved"),
            Exact("ei"),
            Exact("sxsrf"),
            Exact("sca_esv"),
            Exact("uact"),
            Exact("oq"),
            Exact("gs_lcp"),
            Exact("gs_lp"),
            Exact("sclient"),
            Exact("iflsig"),
        ],
        strip_ref_segment: false,
    },
];

impl Hosts {
    pub fn matches(self, host: &str) -> bool {
        match self {
            Any => true,
            Domains(list) => list.iter().any(|d| domain_matches(host, d)),
            Brand(b) => is_brand_host(host, b),
        }
    }
}

impl PathCond {
    pub fn matches(self, path: &str) -> bool {
        match self {
            AnyPath => true,
            Contains(frags) => {
                let p = path.to_ascii_lowercase();
                frags.iter().any(|f| p.contains(f))
            }
        }
    }
}

impl Pat {
    /// `name` is already decoded and lowercased; `value` likewise.
    pub fn matches(self, name: &str, value: Option<&str>) -> bool {
        match self {
            Exact(n) => name == n,
            Prefix(p) => name.starts_with(p),
            Pair(n, v) => name == n && value == Some(v),
        }
    }
}

/// `host` equals `domain` or is a subdomain of it.
pub fn domain_matches(host: &str, domain: &str) -> bool {
    host == domain
        || (host.len() > domain.len() && host.ends_with(domain) && {
            host.as_bytes()[host.len() - domain.len() - 1] == b'.'
        })
}

/// True for `brand.<tld>`, `brand.co.<tld>`, `x.brand.<tld>` and the like:
/// a label equal to `brand` followed by one or two labels.
pub fn is_brand_host(host: &str, brand: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    labels
        .iter()
        .position(|l| *l == brand)
        .is_some_and(|i| matches!(labels.len() - i - 1, 1 | 2))
}
