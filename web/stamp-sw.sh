#!/bin/sh
# Trunk post-build hook: replaces __HEXABIT_BUILD__ in the staged sw.js with
# "<version from Cargo.toml>-<hash of the built files>".
set -eu
cd "$TRUNK_SOURCE_DIR"
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
hash=$(cat "$TRUNK_STAGING_DIR/index.html" "$TRUNK_STAGING_DIR/hexabit.js" \
    "$TRUNK_STAGING_DIR/hexabit_bg.wasm" "$TRUNK_STAGING_DIR/manifest.json" |
    sha256sum | cut -c1-12)
sed -i.bak "s/__HEXABIT_BUILD__/$version-$hash/" "$TRUNK_STAGING_DIR/sw.js"
rm -f "$TRUNK_STAGING_DIR/sw.js.bak"
echo "sw.js: build $version-$hash"
