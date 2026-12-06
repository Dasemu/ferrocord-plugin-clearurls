#!/bin/sh
# Builds the plugin and packages dist/<id>-<version>.ferroplug (+ .sha256).
# A .ferroplug is a zip with plugin.toml and plugin.wasm at the top level.
set -eu
cd "$(dirname "$0")"

id=$(sed -n 's/^id = "\(.*\)"/\1/p' plugin.toml | head -n1)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' plugin.toml | head -n1)
crate_version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
[ "$version" = "$crate_version" ] || {
    echo "plugin.toml ($version) and Cargo.toml ($crate_version) versions differ" >&2
    exit 1
}

cargo build --release --target wasm32-unknown-unknown
target_dir=${CARGO_TARGET_DIR:-target}
wasm="$target_dir/wasm32-unknown-unknown/release/clearurls.wasm"

out="dist/$id-$version.ferroplug"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p dist
cp plugin.toml "$stage/plugin.toml"
cp "$wasm" "$stage/plugin.wasm"
cp README.md "$stage/README.md"
rm -f "$out"
# -X: no extra attributes, -j: flat paths, fixed order for stable output.
(cd "$stage" && zip -X -q "$OLDPWD/$out" plugin.toml plugin.wasm README.md)
(cd dist && sha256sum "$(basename "$out")" > "$(basename "$out").sha256")
ls -l "$out" "$out.sha256"
cat "$out.sha256"
