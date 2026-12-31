# Contributing

## Build

[rustup](https://rustup.rs) installs the toolchain that `rust-toolchain.toml` names on the first
call of Cargo. Then:

```sh
cargo run --example gallery
```

shows everything in one window. Its keys are listed at the top of `examples/gallery/main.rs`.

The first build compiles all of Rune and takes several minutes.

## Check

```sh
scripts/check.sh          # everything
scripts/check.sh quick    # without the tests
```

All checks run on your computer. There are no workflows on GitHub. The script runs, in this order: a
look at the prose, `cargo fmt`, Clippy, rustdoc, the tests and the examples in the documentation.
Warnings count as errors.

[cargo-nextest](https://nexte.st) is used if you have it. Without it the same tests run one at a
time.

Most tests of what is drawn need a graphics adapter. A software Vulkan driver will do, such as
Mesa's lavapipe (`mesa-vulkan-drivers` on Debian and Ubuntu). Without any adapter those tests are
skipped, and the script says how many and which. That is enough to work on, but not to say that a
change to the shaders is right.

A test of time can fail while the computer is busy. Run it alone before you believe it:

```sh
cargo nextest run -E 'test(name_of_the_test)'
```

## Pictures

Look at what you draw. Only the first of these opens a window:

| Command | For |
|---|---|
| `cargo run --example gallery` | try it by hand |
| `cargo run --example strips -- <directory> [motion] [ground] [scale]` | every motion frame by frame, as sheets |
| `cargo run --example gallery -- --snap <file.png> --scene <name> --scale 2` | one scene of the gallery; `--list-scenes` names them |
| `cargo run --example notes -- --snap <file.png> --scene <name> --scale 2` | the same of a whole app |
| `scripts/pictures.sh` | all pictures of the README, drawn anew into `assets/` |

`--size 412x860`, `--theme dark`, `--text-scale 1.6` and `--prefer` with `increase-contrast`,
`reduce-transparency` or `reduce-motion` go with `--snap`. Look at a change in all of them.

Pictures in `assets/` are made by that script and never by hand, so that one command brings them up
to date. `scripts/pictures.sh hero` draws one alone. The script needs `cwebp` and `img2webp`,
from libwebp. All that is in them is computed in `examples/`. Keep it that way: nothing in this repository may need
the permission of anyone else. Other sheets do not belong in git.

## House style

- **Code.** `unsafe` is forbidden. The library has no `unwrap`, `expect` or `panic`, and slices are
  not indexed. A lint is silenced only with `#[expect(..., reason = "...")]`. Rune is the only
  dependency.
- **Versions.** The crate is written for the toolchain in `rust-toolchain.toml`, and `rust-version`
  names the same release. Older compilers are not supported. Raise both, or the revision of Rune, in
  a commit of its own.
- **Numbers.** A number has its source beside it: a link, a formula or a test that measured it. None
  is made up.
- **Tests.** A fix or a feature brings a test that fails without it. Break the code once to see that
  it does. A test is named after what holds: `a_piece_that_is_away_cannot_be_pressed`.
- **Public items** are documented, with an example where that helps. The first line says what it is,
  the rest why and when.
- **Prose** is plain and short, in British spelling. No em dashes, no emoji. What is unfinished is a
  known limit in the README, not a note in the code.
- **Commits** are small. The subject is an imperative of 72 characters at most, and the body says
  why in at most five lines.
- **[CHANGELOG.md](CHANGELOG.md)** gets a line for every change that a user of the crate can notice.

By contributing you agree that your work is under the [MIT licence](LICENSE). If it follows someone
else's, say so in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
