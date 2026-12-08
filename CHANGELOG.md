# Changelog

## [1.1.0]

- After a send that cleaned links, a short toast says how many ("2 links cleaned" /
  "2 enlaces limpiados"). New setting `notify` (default on).
- `/clearurls test <url>` answers in the app's language (English or Spanish).
- Requires Ferrocord 0.23.0 or newer (`TransformOutput.notice`, `LoadInfo.locale`).
  Permissions unchanged (`transform_outgoing` only).

## [1.0.0]

- First release.
- Strips tracking parameters from http(s) links in outgoing messages: `utm_*`,
  `fbclid`, `gclid`, `dclid`, `msclkid`, `mc_eid`, `igshid`, `ref_src`/`ref_url`,
  YouTube/Spotify `si`, YouTube `feature=share`, X/Twitter `s`/`t` on status links,
  Amazon (`/ref=` segments, `tag`, `psc`, `pd_rd_*`, `pf_rd_*`, ...), TikTok, Reddit,
  Instagram, AliExpress and Google search noise (`ved`, `ei`, `sxsrf`, ...).
- Settings: on/off, extra parameters, domain allowlist, optional cleaning inside code
  and `<...>` links.
- `/clearurls test <url>` shows the cleaned link in a toast.
