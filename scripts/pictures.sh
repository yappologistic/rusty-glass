#!/bin/sh
# Draws the pictures of the README anew and packs them into assets/.
#
#   scripts/pictures.sh             all of them
#   scripts/pictures.sh hero        one: hero, notes, window, hello, film, strength, materials,
#                                   parts, motion or schemes
#
# It needs a graphics adapter, for which a software Vulkan driver will do, and cwebp and
# img2webp from libwebp. The film takes some minutes, everything else less than one.
# Look at every picture before it is committed.
set -eu
cd "$(dirname "$0")/.."
only=${1:-}

case $only in
"" | hero | notes | window | hello | film | strength | materials | parts | motion | schemes) ;;
*)
    echo "There is no picture called $only." >&2
    exit 1
    ;;
esac

for tool in cwebp img2webp; do
    if ! command -v "$tool" >/dev/null; then
        echo "$tool is missing. It comes with libwebp, often in a package called webp." >&2
        exit 1
    fi
done

raw=$(mktemp -d)
trap 'rm -rf "$raw"' EXIT

# A window of an example: the example, the name of the picture, and what the example is told.
# `figures` rounds its corners afterwards.
window() {
    example=$1
    name=$2
    shift 2
    cargo run --quiet --example "$example" -- \
        --snap "$raw/shot-$name.png" --scale 2 "$@" 2>"$raw/log" || {
        cat "$raw/log" >&2
        exit 1
    }
}

case $only in
"" | notes)
    window notes notes-light --scene light --size 1200x800
    window notes notes-dark --scene archived --size 1200x800
    ;;
esac
case $only in
"" | window)
    window gallery window-light --scene light --size 1200x800
    window gallery window-dark --scene dark-open --size 1200x800
    ;;
esac
case $only in
"" | hello)
    window hello hello-light --theme light --size 480x240
    window hello hello-dark --theme dark --size 480x240
    ;;
esac
cargo run --quiet --example figures -- "$raw" ${only:+"$only"}

mkdir -p assets
for png in "$raw"/*.png; do
    [ -e "$png" ] || continue
    # Below 95 the fine lines that the rim draws are washed out.
    cwebp -quiet -q 95 -m 6 -sharp_yuv "$png" -o "assets/$(basename "$png" .png).webp"
done
for film in "$raw"/film-*; do
    [ -d "$film" ] || continue
    # One frame is there for 17 milliseconds, as long as it was for the springs. Whole ones in between
    # clear away what small changes leave behind.
    img2webp -loop 0 -kmin 9 -kmax 30 -lossy -q 92 -m 6 -d 17 "$film"/*.png -o "assets/$(basename "$film").webp" \
        >/dev/null
done
du -ch assets/*.webp
