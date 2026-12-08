//! Host-side unit tests of the pure cleaning logic.

use clearurls::clean::{Config, clean_text, clean_url};
use clearurls::command::{Lang, notice, reply};

fn c(s: &str) -> String {
    let cfg = Config::default();
    clean_text(s, &cfg).unwrap_or_else(|| s.to_owned())
}

fn cc(s: &str, extra: &str, allow: &str, prot: bool) -> String {
    let cfg = Config::new(extra, allow, prot);
    clean_text(s, &cfg).unwrap_or_else(|| s.to_owned())
}

#[test]
fn generic_utm_and_click_ids() {
    assert_eq!(
        c("https://example.com/p?utm_source=a&utm_medium=b&id=7"),
        "https://example.com/p?id=7"
    );
    assert_eq!(
        c("https://example.com/p?fbclid=abc"),
        "https://example.com/p"
    );
    assert_eq!(
        c("https://example.com/?a=1&gclid=x&dclid=y&msclkid=z&mc_eid=q&igshid=w&b=2"),
        "https://example.com/?a=1&b=2"
    );
}

#[test]
fn utm_names_are_case_insensitive() {
    assert_eq!(
        c("https://example.com/?UTM_Source=x&k=1"),
        "https://example.com/?k=1"
    );
}

#[test]
fn untouched_links_are_byte_identical() {
    for s in [
        "https://example.com/a?b=1&c=2",
        "https://example.com/a?",
        "https://example.com/a?&&x=1",
        "HTTPS://Example.com/Path?Q=1",
        "no link at all",
        "ftp://example.com/?utm_source=x",
        "mailto:a@b.c?utm_source=x",
    ] {
        assert_eq!(clean_text(s, &Config::default()), None, "{s}");
    }
}

#[test]
fn drops_question_mark_when_nothing_remains() {
    assert_eq!(
        c("http://a.com/x?utm_campaign=1&utm_term=2"),
        "http://a.com/x"
    );
    assert_eq!(c("http://a.com?utm_campaign=1"), "http://a.com");
}

#[test]
fn keeps_fragment_and_order() {
    assert_eq!(
        c("https://a.com/p?z=1&utm_source=x&a=2&fbclid=3&m=4#section-2"),
        "https://a.com/p?z=1&a=2&m=4#section-2"
    );
    assert_eq!(
        c("https://a.com/p?fbclid=1#frag?utm_source=x"),
        "https://a.com/p#frag?utm_source=x"
    );
}

#[test]
fn youtube_and_spotify_si() {
    assert_eq!(
        c("https://youtu.be/dQw4w9WgXcQ?si=AbCdEf"),
        "https://youtu.be/dQw4w9WgXcQ"
    );
    assert_eq!(
        c("https://www.youtube.com/watch?v=dQw4w9WgXcQ&feature=share&si=x&t=42"),
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42"
    );
    assert_eq!(
        c("https://open.spotify.com/track/abc?si=0123456789"),
        "https://open.spotify.com/track/abc"
    );
}

#[test]
fn si_and_feature_are_scoped() {
    // `si` means something else elsewhere; only feature=share is dropped.
    assert_eq!(c("https://example.com/?si=3"), "https://example.com/?si=3");
    assert_eq!(
        c("https://youtube.com/watch?v=1&feature=related"),
        "https://youtube.com/watch?v=1&feature=related"
    );
}

#[test]
fn twitter_status_tokens() {
    assert_eq!(
        c("https://x.com/user/status/123?s=20&t=abcDEF"),
        "https://x.com/user/status/123"
    );
    assert_eq!(
        c("https://twitter.com/user/status/123?ref_src=twsrc%5Etfw&s=19"),
        "https://twitter.com/user/status/123"
    );
    // Not a status link: `s` and `t` stay.
    assert_eq!(
        c("https://x.com/search?q=rust&s=typed"),
        "https://x.com/search?q=rust&s=typed"
    );
    assert_eq!(
        c("https://twitter.com/user?ref_src=twsrc"),
        "https://twitter.com/user"
    );
}

#[test]
fn amazon_ref_segment_and_params() {
    assert_eq!(
        c(
            "https://www.amazon.com/Some-Product/dp/B000123456/ref=sr_1_1?crid=XYZ&keywords=usb&qid=1700000000&sr=8-1&tag=aff-20&psc=1"
        ),
        "https://www.amazon.com/Some-Product/dp/B000123456"
    );
    assert_eq!(
        c("https://www.amazon.co.uk/dp/B000123456?pd_rd_w=a&pf_rd_p=b&pd_rd_r=c&th=1"),
        "https://www.amazon.co.uk/dp/B000123456?th=1"
    );
    assert_eq!(
        c("https://amazon.de/gp/product/B00ABC/?content-id=amzn1.sym.x&ref_=ox_sc"),
        "https://amazon.de/gp/product/B00ABC/"
    );
}

#[test]
fn amazon_search_keeps_the_query() {
    assert_eq!(
        c("https://www.amazon.com/s?k=usb&keywords=usb+hub&ref=nb_sb_noss"),
        "https://www.amazon.com/s?k=usb&keywords=usb+hub"
    );
}

#[test]
fn amazon_lookalike_hosts_are_not_matched() {
    assert_eq!(
        c("https://amazon.example.org.evil.io/dp/B0?tag=x"),
        "https://amazon.example.org.evil.io/dp/B0?tag=x"
    );
    assert_eq!(
        c("https://notamazon.com/dp/B0?tag=x"),
        "https://notamazon.com/dp/B0?tag=x"
    );
}

#[test]
fn tiktok_reddit_instagram_aliexpress() {
    assert_eq!(
        c(
            "https://www.tiktok.com/@u/video/1?_r=1&_t=8abc&is_from_webapp=1&sender_device=pc&lang=en"
        ),
        "https://www.tiktok.com/@u/video/1?lang=en"
    );
    assert_eq!(
        c(
            "https://www.reddit.com/r/rust/comments/abc/title/?utm_source=share&utm_medium=web2x&context=3&share_id=xyz"
        ),
        "https://www.reddit.com/r/rust/comments/abc/title/?context=3"
    );
    assert_eq!(
        c("https://www.instagram.com/p/Cabc/?igsh=MXV4&img_index=2"),
        "https://www.instagram.com/p/Cabc/?img_index=2"
    );
    assert_eq!(
        c(
            "https://www.aliexpress.com/item/100500.html?spm=a2g0o.home&aff_fcid=1&algo_pvid=2&pdp_npi=3&sku=blue"
        ),
        "https://www.aliexpress.com/item/100500.html?sku=blue"
    );
}

#[test]
fn google_search_noise() {
    assert_eq!(
        c("https://www.google.com/search?q=rust+lang&sxsrf=ABC&ved=2ah&ei=xyz&oq=rust"),
        "https://www.google.com/search?q=rust+lang"
    );
    // Other Google pages are left alone.
    assert_eq!(
        c("https://www.google.com/maps?ei=1"),
        "https://www.google.com/maps?ei=1"
    );
    assert_eq!(
        c("https://www.google.es/search?q=a&ved=1"),
        "https://www.google.es/search?q=a"
    );
}

#[test]
fn multiple_urls_in_one_message() {
    assert_eq!(
        c("a https://a.com/?utm_source=1 b https://b.com/?x=1&fbclid=2 c https://c.com/ok"),
        "a https://a.com/ b https://b.com/?x=1 c https://c.com/ok"
    );
    assert_eq!(
        c("https://a.com/?fbclid=1\nhttps://b.com/?gclid=2"),
        "https://a.com/\nhttps://b.com/"
    );
}

#[test]
fn punctuation_after_urls_is_preserved() {
    assert_eq!(
        c("see https://a.com/x?utm_source=1."),
        "see https://a.com/x."
    );
    assert_eq!(c("(https://a.com/x?utm_source=1)"), "(https://a.com/x)");
    assert_eq!(c("wow https://a.com/x?fbclid=1!!"), "wow https://a.com/x!!");
    assert_eq!(c("a, https://a.com/?fbclid=1, b"), "a, https://a.com/, b");
    assert_eq!(
        c("[docs](https://a.com/d?utm_source=x)"),
        "[docs](https://a.com/d)"
    );
    assert_eq!(c("||https://a.com/?fbclid=1||"), "||https://a.com/||");
    assert_eq!(c("**https://a.com/?fbclid=1**"), "**https://a.com/**");
    assert_eq!(c("\"https://a.com/?fbclid=1\""), "\"https://a.com/\"");
    // Balanced parentheses belong to the link.
    assert_eq!(
        c("https://en.wikipedia.org/wiki/Rust_(language)?utm_source=x"),
        "https://en.wikipedia.org/wiki/Rust_(language)"
    );
    assert_eq!(c("https://a.com/?fbclid=1。次の"), "https://a.com/。次の");
}

#[test]
fn encoded_characters() {
    // Percent-encoded parameter names are decoded before matching.
    assert_eq!(c("https://a.com/?utm%5Fsource=x&k=1"), "https://a.com/?k=1");
    assert_eq!(c("https://a.com/?%66bclid=1&k=1"), "https://a.com/?k=1");
    // Encoded values of the kept params stay byte for byte.
    assert_eq!(
        c("https://a.com/?q=a%20b%2Bc&utm_source=x&r=%E2%9C%93"),
        "https://a.com/?q=a%20b%2Bc&r=%E2%9C%93"
    );
    // An invalid or truncated escape never panics.
    assert_eq!(
        c("https://a.com/?%zz=1&%2=2&utm_source=x"),
        "https://a.com/?%zz=1&%2=2"
    );
    // The feature=share pair also matches its encoded form.
    assert_eq!(
        c("https://youtube.com/watch?v=1&feature=%73hare"),
        "https://youtube.com/watch?v=1"
    );
}

#[test]
fn idn_and_unicode_hosts() {
    assert_eq!(
        c("https://bücher.example/p?utm_source=x&a=1"),
        "https://bücher.example/p?a=1"
    );
    assert_eq!(
        c("https://xn--bcher-kva.example/p?fbclid=1"),
        "https://xn--bcher-kva.example/p"
    );
    assert_eq!(
        c("https://例え.jp/?utm_source=1 おわり"),
        "https://例え.jp/ おわり"
    );
    // The allowlist matches the host as written (lowercased).
    assert_eq!(
        cc(
            "https://Bücher.example/p?utm_source=x",
            "",
            "bücher.example",
            false
        ),
        "https://Bücher.example/p?utm_source=x"
    );
}

#[test]
fn ports_userinfo_and_ipv6() {
    assert_eq!(
        c("http://localhost:8080/p?utm_source=x&a=1"),
        "http://localhost:8080/p?a=1"
    );
    assert_eq!(
        c("https://user:pw@a.com:8443/p?fbclid=1"),
        "https://user:pw@a.com:8443/p"
    );
    assert_eq!(c("http://[::1]:3000/?utm_source=1"), "http://[::1]:3000/");
    assert_eq!(
        c("https://www.amazon.com:443/dp/B0/ref=x?tag=1"),
        "https://www.amazon.com:443/dp/B0"
    );
    // A port does not hide the host from site rules.
    assert_eq!(
        c("https://youtu.be:443/abc?si=1"),
        "https://youtu.be:443/abc"
    );
}

#[test]
fn code_spans_fences_and_angle_brackets_are_left_alone() {
    let a = "`https://a.com/?utm_source=x` https://a.com/?utm_source=x";
    assert_eq!(c(a), "`https://a.com/?utm_source=x` https://a.com/");
    let f = "```\nhttps://a.com/?fbclid=1\n```\nhttps://b.com/?fbclid=1";
    assert_eq!(c(f), "```\nhttps://a.com/?fbclid=1\n```\nhttps://b.com/");
    assert_eq!(
        c("<https://a.com/?utm_source=x> https://a.com/?utm_source=x"),
        "<https://a.com/?utm_source=x> https://a.com/"
    );
    assert_eq!(
        c("``a ` b https://a.com/?fbclid=1 ``"),
        "``a ` b https://a.com/?fbclid=1 ``"
    );
    // Unclosed fence: everything after stays as typed; a lone backtick is literal.
    assert_eq!(
        c("```\nhttps://a.com/?fbclid=1"),
        "```\nhttps://a.com/?fbclid=1"
    );
    assert_eq!(c("it` https://a.com/?fbclid=1"), "it` https://a.com/");
}

#[test]
fn protected_regions_can_be_cleaned_by_setting() {
    assert_eq!(
        cc("`https://a.com/?fbclid=1`", "", "", true),
        "`https://a.com/`"
    );
    assert_eq!(
        cc("<https://a.com/?fbclid=1>", "", "", true),
        "<https://a.com/>"
    );
    assert_eq!(
        cc("```\nhttps://a.com/?fbclid=1\n```", "", "", true),
        "```\nhttps://a.com/\n```"
    );
}

#[test]
fn extra_parameters() {
    assert_eq!(
        cc(
            "https://a.com/?ref=nav&k=1&Campaign_Id=3",
            "ref, campaign_*",
            "",
            false
        ),
        "https://a.com/?k=1"
    );
    assert_eq!(
        cc("https://a.com/?foo=1", "FOO", "", false),
        "https://a.com/"
    );
    // Blank entries and stray separators are ignored.
    assert_eq!(
        cc("https://a.com/?foo=1&bar=2", " , foo ;; ", "", false),
        "https://a.com/?bar=2"
    );
}

#[test]
fn allowlist_covers_subdomains_only() {
    let s = "https://sub.example.com/p?utm_source=x";
    assert_eq!(cc(s, "", "example.com", false), s);
    assert_eq!(
        cc(
            "https://example.com:8080/p?utm_source=x",
            "",
            "https://Example.com/",
            false
        ),
        "https://example.com:8080/p?utm_source=x"
    );
    assert_eq!(
        cc(
            "https://*.example.com/p?utm_source=x",
            "",
            "*.example.com",
            false
        ),
        "https://*.example.com/p?utm_source=x"
    );
    // A look-alike domain is not covered.
    assert_eq!(
        cc(
            "https://badexample.com/p?utm_source=x",
            "",
            "example.com",
            false
        ),
        "https://badexample.com/p"
    );
    // Allowlist also beats extra parameters.
    assert_eq!(
        cc("https://example.com/?foo=1", "foo", "example.com", false),
        "https://example.com/?foo=1"
    );
}

#[test]
fn url_boundaries() {
    // Not a link: the scheme is glued to a word.
    assert_eq!(
        c("xhttps://a.com/?utm_source=1"),
        "xhttps://a.com/?utm_source=1"
    );
    // Bare scheme or empty host: untouched, no panic.
    assert_eq!(c("https://"), "https://");
    assert_eq!(
        c("see https:// and http://?utm_source=x"),
        "see https:// and http://?utm_source=x"
    );
    // Uppercase scheme is still a link.
    assert_eq!(c("HTTPS://a.com/?utm_source=1"), "HTTPS://a.com/");
    // A link nested in another link's query is not rewritten.
    assert_eq!(
        c("https://a.com/r?u=https://b.com/?utm_source=x"),
        "https://a.com/r?u=https://b.com/?utm_source=x"
    );
}

#[test]
fn empty_and_odd_inputs() {
    assert_eq!(clean_text("", &Config::default()), None);
    assert_eq!(
        clean_url("https://a.com/?utm_source=1", &Config::default()),
        "https://a.com/"
    );
    assert_eq!(clean_url("not a url", &Config::default()), "not a url");
    assert_eq!(c("https://a.com/?=1&utm_source=2"), "https://a.com/?=1");
    assert_eq!(c("https://a.com/?utm_source&k"), "https://a.com/?k");
}

#[test]
fn test_command_replies() {
    let cfg = Config::default();
    assert_eq!(
        reply("test https://youtu.be/a?si=1&t=5", &cfg, Lang::En),
        "Cleaned: https://youtu.be/a?t=5"
    );
    assert_eq!(
        reply("test https://a.com/ok", &cfg, Lang::En),
        "Nothing to remove: https://a.com/ok"
    );
    assert_eq!(
        reply("test hello", &cfg, Lang::En),
        "No http(s) link found."
    );
    assert_eq!(reply("", &cfg, Lang::En), "Usage: /clearurls test <url>");
    assert_eq!(
        reply("test", &cfg, Lang::En),
        "Usage: /clearurls test <url>"
    );
    assert_eq!(
        reply("clean https://a.com", &cfg, Lang::En),
        "Usage: /clearurls test <url>"
    );
    // The test works on `<...>` links too, and is cut to the toast limit.
    assert_eq!(
        reply("TEST <https://a.com/?fbclid=1>", &cfg, Lang::En),
        "Cleaned: <https://a.com/>"
    );
    let long = format!("test https://a.com/{}?fbclid=1", "x".repeat(400));
    let out = reply(&long, &cfg, Lang::En);
    assert_eq!(out.chars().count(), 200);
    assert!(out.ends_with('…'));
}

#[test]
fn oversized_text_is_left_alone() {
    let big = format!(
        "{} https://a.com/?utm_source=x",
        "a".repeat(clearurls::clean::MAX_TEXT_BYTES)
    );
    assert_eq!(clean_text(&big, &Config::default()), None);
}

#[test]
fn link_count_is_bounded() {
    use clearurls::clean::MAX_LINKS;
    let one = "https://a.com/?fbclid=1 ";
    let out = c(&one.repeat(MAX_LINKS + 5));
    assert_eq!(
        out,
        format!("{}{}", "https://a.com/ ".repeat(MAX_LINKS), one.repeat(5))
    );
}

#[test]
fn spanish_command_and_notice() {
    let cfg = Config::default();
    assert_eq!(
        reply("test https://youtu.be/a?si=1", &cfg, Lang::Es),
        "Limpio: https://youtu.be/a"
    );
    assert_eq!(
        reply("test https://a.com/ok", &cfg, Lang::Es),
        "Nada que quitar: https://a.com/ok"
    );
    assert_eq!(reply("", &cfg, Lang::Es), "Uso: /clearurls test <url>");
    assert_eq!(notice(1, Lang::Es), "1 enlace limpiado");
    assert_eq!(notice(3, Lang::Es), "3 enlaces limpiados");
    assert_eq!(notice(3, Lang::En), "3 links cleaned");
}
