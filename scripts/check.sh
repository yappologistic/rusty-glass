#!/bin/sh
# Every check of this repository, in one command.
#
#   scripts/check.sh          all of it
#   scripts/check.sh quick    without the tests
#
# Tests run with cargo-nextest where it is installed, and with cargo test where it is not. Without a
# graphics adapter the tests that draw cannot run: they are counted and named, and the rest has to
# pass. A software Vulkan driver such as Mesa's lavapipe is adapter enough.
set -eu
cd "$(dirname "$0")/.."

step() { printf '\n== %s\n' "$1"; }
fail() {
    printf '\nFAILED: %s\n' "$1" >&2
    exit 1
}

# Tracked files that are written by hand, without this one, which has to name what it looks for.
text() { git grep --untracked -InE "$1" -- ':!LICENSES' ':!Cargo.lock' ':!scripts/check.sh'; }

step "prose"
text "$(printf '\342\200\224')" && fail "an em dash: use a comma, a colon or two sentences"
text "$(printf '\360\237')" && fail "an emoji"
text 'TODO|FIXME|XXX|HACK' && fail "unfinished work: do it, or say in the docs that it is a limit"
git diff --check "$(git hash-object -t tree /dev/null)" -- ':!LICENSES' || fail "white space"
[ ! -e .github/workflows ] || fail "a workflow: checks run here, not on GitHub"
# Links from one file of the repository to another.
git ls-files --cached --others --exclude-standard '*.md' | while read -r page; do
    grep -oE '(\]\(|src(set)?=")[^)" #]+' "$page" | sed -E 's/^(\]\(|src(set)?=")//' |
        grep -vE '^[a-z]+:' | while read -r link; do
        [ -e "$(dirname "$page")/$link" ] || {
            echo "$page: $link does not exist"
            exit 1
        }
    done || exit 1
done || fail "a link that leads nowhere"
echo "fine"

step "format"
cargo fmt --check || fail "run cargo fmt"

step "clippy"
cargo clippy --all-targets --quiet -- -D warnings || fail "clippy"

step "documentation"
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --quiet || fail "rustdoc"

if [ "${1:-}" = quick ]; then
    printf '\nAll fine. The tests were not run.\n'
    exit 0
fi

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
log=$scratch/log

step "graphics adapter"
if cargo run --quiet --example strips -- "$scratch" strength light-white >"$log" 2>&1; then
    echo "found"
    if cargo nextest --version >/dev/null 2>&1; then
        step "tests, with cargo-nextest"
        cargo nextest run || fail "tests"
    else
        step "tests, with cargo test"
        # One at a time: some measure what is allocated or how long a frame takes.
        cargo test --lib --tests -- --test-threads=1 || fail "tests"
    fi
    skipped=0
elif grep -q "no GPU adapter" "$log"; then
    echo "none: the tests that draw will be skipped"
    step "tests that need no adapter"
    # Rune says in the output of a test why it could not draw. A test that failed and did not say
    # so has failed.
    cargo test --lib --tests --no-fail-fast >"$log" 2>&1 || true
    grep -q '^test result:' "$log" || { cat "$log"; fail "tests do not build"; }
    awk '
        /^---- .* stdout ----$/ { name = $2; failed[name] = 1 }
        /no GPU adapter/ && name { skipped[name] = 1 }
        /^test result:/ { name = ""; passed += $4 }
        END {
            for (name in failed) print (name in skipped ? "skipped " : "failed ") name
            print "passed " passed
        }
    ' "$log" | sort >"$scratch/tests"
    grep -E '^(skipped|passed)' "$scratch/tests"
    if grep '^failed' "$scratch/tests"; then
        # What each of them said.
        awk '
            NR == FNR { if ($1 == "failed") said[$2] = 1; next }
            /^---- .* stdout ----$/ { show = ($2 in said) }
            /^failures:$/ { show = 0 }
            show
        ' "$scratch/tests" "$log"
        fail "tests"
    fi
    skipped=$(grep -c '^skipped' "$scratch/tests" || true)
else
    cat "$log"
    fail "the example strips"
fi

step "examples in the documentation"
cargo test --doc --quiet || fail "doc tests"

if [ "$skipped" -gt 0 ]; then
    printf '\nAll fine, but %s tests that draw were SKIPPED: there is no graphics adapter.\n' "$skipped"
else
    printf '\nAll fine.\n'
fi
