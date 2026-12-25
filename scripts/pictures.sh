#!/bin/sh
# Draws the pictures of the README anew and packs them into assets/.
#
#   scripts/pictures.sh [figure]
#
# It needs a graphics adapter, for which a software Vulkan driver will do, and cwebp from libwebp.
# Look at every picture before it is committed.
set -eu
cd "$(dirname "$0")/.."

if ! command -v cwebp >/dev/null; then
    echo "cwebp is missing. It comes with libwebp, often in a package called webp." >&2
    exit 1
fi

raw=$(mktemp -d)
trap 'rm -rf "$raw"' EXIT
cargo run --quiet --example figures -- "$raw" "$@"

mkdir -p assets
for png in "$raw"/*.png; do
    # Below 95 the fine lines that the rim draws are washed out.
    cwebp -quiet -q 95 -m 6 -sharp_yuv "$png" -o "assets/$(basename "$png" .png).webp"
done
du -ch assets/*.webp
