# Contributing

Thanks for helping. The plugin is small on purpose: pure Rust, one permission
(`transform_outgoing`), no network, no storage.

- Rules live in `src/rules.rs` (a data table); matching and rewriting in
  `src/clean.rs`; the WASM glue in `src/lib.rs`. Keep logic in the pure modules
  so `cargo test` covers it on the host.
- A new rule needs a test in `tests/clean.rs` for what it strips and for what it
  must leave alone. Prefer scoping a parameter to its site: a generic name that
  means something else elsewhere (like `si`, `s`, `t`) breaks links.
- Before a PR: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`,
  `cargo clippy --release --target wasm32-unknown-unknown -- -D warnings`,
  `./build.sh && CLEARURLS_EXPECT_WASM=1 cargo test`.
- Conventional Commits (`feat:`, `fix:`, `docs:`, `test:`, `chore:`).
- To build against a local Ferrocord checkout copy `.cargo/config.toml.example`
  to `.cargo/config.toml` (git-ignored) and fix the path.
- Branch from `development` as `feat/*` or `fix/*` and open the PR against `development`.
  The version is bumped automatically (see the Git workflow section in `CLAUDE.md`), never by hand.  The release workflow attaches the `.ferroplug` and its `.sha256`.
