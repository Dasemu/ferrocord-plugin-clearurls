# ClearURLs for Ferrocord

A [Ferrocord](https://github.com/FerroApps/Ferrocord) plugin, inspired by Vencord's
ClearURLs. It removes tracking parameters from the links in the messages **you send**,
so you do not hand `utm_source`, `fbclid`, `?si=` and friends to everyone in the chat.

Pure and offline: no network, no storage, no access to other people's messages.

## What it cleans

| Where | Removed |
|---|---|
| Any site | `utm_*`, `fbclid`, `gclid`, `gclsrc`, `dclid`, `gbraid`, `wbraid`, `msclkid`, `twclid`, `yclid`, `mc_eid`, `mc_cid`, `igshid`, `_hsenc`, `_hsmi`, `ref_src`, `ref_url` |
| YouTube, Spotify | `si`; YouTube also `feature=share` |
| x.com, twitter.com (status links) | `s`, `t` |
| Amazon (any country) | `/ref=...` path segments, `ref`, `pd_rd_*`, `pf_rd_*`, `linkCode`, ...; on product pages also `tag`, `psc`, `content-id`, `qid`, `sr`, `keywords`, `crid`, `sprefix` |
| TikTok | `_r`, `_t`, `is_from_webapp`, `sender_device`, `is_copy_url`, `share_app_id` |
| Reddit | `share_id`, `rdt`, `ref*`, `correlation_id` (and `utm_*`) |
| Instagram | `igsh`, `igshid` |
| AliExpress | `spm`, `scm*`, `pvid`, `aff_*`, `algo_*`, ... |
| Google search | `ved`, `ei`, `sxsrf`, `sca_esv`, `oq`, `gs_lcp`, ... (never `q`) |

Only `http://` and `https://` links are touched. The rest of the link is preserved:
the fragment, the order of the remaining parameters, the port, percent-encoding. A
link with nothing to remove is sent byte for byte as typed, and `?` is dropped when no
parameter is left. Links inside `` `code` ``, fenced code blocks and `<angle brackets>`
(the usual "no embed" form) are left alone unless you turn that on.

## Permissions

| Permission | Why |
|---|---|
| `transform_outgoing` | rewrites the text of a message you send, before it is sent. |

Nothing else: no `network_hosts`, no `send_messages`, no `storage`. The plugin never
sends anything on its own.

## Settings

| Setting | Default | |
|---|---|---|
| Clean links (`enabled`) | on | Master switch. |
| Extra parameters to strip (`extra_params`) | empty | Comma-separated names removed from every link. A trailing `*` matches a prefix: `ref, campaign_*`. |
| Allowlist domains (`allowlist`) | empty | Comma-separated domains whose links are never touched (subdomains included): `example.com, example.org`. |
| Also clean code and `<links>` (`clean_protected`) | off | Clean links inside code spans, code blocks and `<...>` too. |
| Notify when links are cleaned (`notify`) | on | Toast after a send that cleaned links: "2 links cleaned" / "2 enlaces limpiados". |

## Command

`/clearurls test <url>` shows a toast with the cleaned link (or "Nothing to remove").
Messages are in English or Spanish, following Ferrocord's language.
It never sends anything. The toast is the only output the host offers a command
without extra permissions; inserting into the composer would need the `composer`
permission, which this plugin does not ask for.

## Requirements

Requires Ferrocord 0.23.0 or newer (the send notice and the app language are new in
that version; older versions refuse the plugin).

## Install

1. Download `clearurls-<version>.ferroplug` (and `.sha256`) from the
   [Releases](../../releases) page and verify it: `sha256sum -c clearurls-<version>.ferroplug.sha256`.
2. In Ferrocord: User Settings → Plugins → **Install from file** (or **Browse** the
   in-app catalog when your version has one). With a version that has neither, copy
   the `.ferroplug` into the plugins folder (`~/.config/ferrocord/plugins/` on Linux)
   and press **Reload plugins**.
3. Enable **ClearURLs**. Plugins are off by default and Ferrocord shows the permission
   it asks for before you confirm.

## Build

```sh
rustup target add wasm32-unknown-unknown
./build.sh        # dist/clearurls-<version>.ferroplug + .sha256
cargo test        # logic tests; the wasm load test needs ./build.sh first
```

The SDK is a git dependency on Ferrocord's `development` branch.

## Limits

Messages over 16 KiB are sent as typed, and at most 100 links per message are cleaned
(the transform has a fuel budget; Discord's limit is 4000 characters anyway). Short
links that hide the destination (`t.co`, `amzn.to`, ...) cannot be cleaned without a
network request, which this plugin deliberately never makes.

## License

MIT, see [LICENSE](LICENSE). Not affiliated with Discord or the ClearURLs project.
