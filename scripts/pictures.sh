#!/bin/sh
# Draws the pictures of the README anew and packs them into assets/.
#
#   scripts/pictures.sh             all of them
#   scripts/pictures.sh hero        one: hero, notes, window, strength, materials, parts,
#                                   motion or schemes
#
# It needs a graphics adapter, for which a software Vulkan driver will do, and cwebp from libwebp.
# Look at every picture before it is committed.
set -eu
cd "$(dirname "$0")/.."
only=${1:-}

case $only in
"" | hero | notes | window | strength | materials | parts | motion | schemes) ;;
*)
    echo "There is no picture called $only." >&2
    exit 1
    ;;
esac

if ! command -v cwebp >/dev/null; then
    echo "cwebp is missing. It comes with libwebp, often in a package called webp." >&2
    exit 1
fi

raw=$(mktemp -d)
trap 'rm -rf "$raw"' EXIT

# A scene of an example: the example, the name of the picture, the scene, and the size of the window.
scene() {
    cargo run --quiet --example "$1" -- \
        --snap "$raw/$2.png" --scene "$3" --size "$4" --scale 2 2>"$raw/log" || {
        cat "$raw/log" >&2
        exit 1
    }
}

case $only in
"" | hero)
    scene gallery hero-light banner 1200x500
    scene gallery hero-dark banner-dark 1200x500
    ;;
esac
case $only in
"" | notes)
    scene notes notes-light light 1200x800
    scene notes notes-dark archived 1200x800
    ;;
esac
case $only in
"" | window)
    scene gallery window-light light 1200x800
    scene gallery window-dark dark-open 1200x800
    ;;
esac
case $only in
hero | notes | window) ;;
"") cargo run --quiet --example figures -- "$raw" ;;
*) cargo run --quiet --example figures -- "$raw" "$only" ;;
esac

mkdir -p assets
for png in "$raw"/*.png; do
    # Below 95 the fine lines that the rim draws are washed out.
    cwebp -quiet -q 95 -m 6 -sharp_yuv "$png" -o "assets/$(basename "$png" .png).webp"
done
du -ch assets/*.webp
