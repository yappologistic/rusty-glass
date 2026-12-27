# Rusty Glass

**Liquid glass and Material 3, together, for apps in Rust.**

Bars, buttons and menus of glass that bend what is behind them, join and part like drops, and take
their colours from a Material scheme. For [Rune](https://github.com/anomalyco/rune), a user
interface framework that draws on the GPU.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.webp">
  <img src="assets/hero-light.webp" width="1200" alt="Controls of glass over violet hills at dusk: a row of three choices at the top, a pause button between two narrow ones in the middle, and at the foot a toolbar with a slider and a floating button beside it.">
</picture>

[Why both](#why-both) · [Install](#install) · [Quick start](#quick-start) ·
[When glass](#when-glass-when-material) · [Components](#components) · [Materials](#materials) ·
[How much glass](#how-much-glass) · [Material 3](#material-3) · [Motion](#motion) ·
[Accessibility](#accessibility) · [Performance](#performance) · [Limits](#known-limits)

## Why both

Google's Material 3 and Apple's Liquid Glass answer different questions.

- **Material 3 says what an app looks like.** Every colour, corner, spring and line of type comes
  from a system, and one seed colour is enough to begin.
- **Liquid Glass says what floats over it.** Controls and navigation are a layer of their own, and
  the content goes on underneath. Apple keeps glass out of the [content
  layer](https://developer.apple.com/design/human-interface-guidelines/materials).

So they fit into one another: Material makes the page, glass carries what lies on top, and both take
their colours from the same scheme. The hard part is where they meet: Material's inks are chosen for
opaque surfaces and can fail on glass, and thin glass loses its colour to the picture behind it.
Rusty Glass works out how much glass each pair of colours can bear before words become hard to read,
and stops there.

## What is in it

- **Glass** as an optical material: a faint sharp picture in a haze, a thick rim that bends it and
  catches light, shadows, and pieces that join when they come near.
- **Motion** that needs no animation code. The app says what is there, and springs find the way.
  Colours run into each other while pieces join, and one symbol turns into the next.
- **Material 3**: schemes from a seed with the 2025 rules, the type and shape scales, motion
  springs, elevation, states, window classes, and the way from every colour role to glass.
- **Components**: buttons alone and connected, toolbar, navigation, menus, slider, switch, progress
  with Material's wave and more, with Material's sizes and roles on glass.
- **Parts around the glass**: a selection that slides, soft and hard ends for content that scrolls
  under a bar, concentric corners.
- **Answers to the system**: reduced motion, reduced transparency, increased contrast, windows that
  are not in use.

## Install

Rusty Glass and Rune are used from git. Your app has to name the same revision of Rune as this
crate:

```toml
[dependencies]
rusty-glass = { git = "https://github.com/yappologistic/rusty-glass" }
rune = { git = "https://github.com/anomalyco/rune", rev = "fe9b5cfd5409a32d66958d3ecad4645197ae2c75" }
```

It needs Rust 1.100 or later. On Linux, Rune opens windows with [two small
libraries](https://github.com/anomalyco/rune/blob/fe9b5cfd5409a32d66958d3ecad4645197ae2c75/crates/rune/README.md#linux-system-packages).

Both are young. Rune calls itself pre-release, and Rusty Glass has no release yet: names and looks
can still change, and the [changelog](CHANGELOG.md) says when they do. Cargo stays at the commit in
your `Cargo.lock` until you run `cargo update`. Rusty Glass is developed and tested on Linux. Rune
runs on macOS, Windows and other systems too, but the glass has not been tested there.

## Quick start

Two buttons over a page. A press on the first sends the second back into it.

```rust,no_run
use rune::{App, AppSpec, Color, Cx, El, el, row};
use rusty_glass::components::{Button, Size};
use rusty_glass::material3::{Role, Seed};
use rusty_glass::{Env, GlassCompositor, Stage};

#[derive(Default)]
struct Player {
    glass: Stage, // It remembers the pieces of glass and moves them.
    paused: bool,
}

fn view(player: &Player, cx: &mut Cx<Player>) -> El {
    // Every colour comes from one seed, as light, dark and strong as the system is.
    let seed = Seed::new(Color::srgb(0x0067_50a4)).system_contrast(cx);
    let scheme = seed.scheme(cx.system_dark());
    // Larger text of the system makes everything larger.
    cx.zoom(cx.system_text_scale());
    // What else the person asked for, such as less motion, and the ink of the focus ring.
    player.glass.set_env(Env::of(cx, scheme.on_surface));

    // Pieces of one group can join.
    let mut group = player.glass.group("transport");
    let label = if player.paused { "Play" } else { "Pause" };
    let play = Button::new(&scheme, "play", label)
        .size(Size::Medium)
        .color(Role::Primary)
        .on_press(|player: &mut Player| player.paused = !player.paused)
        .el(&mut group);
    let next = Button::new(&scheme, "next", "Next")
        .size(Size::Medium)
        .behind("play") // It comes out of the other button, and goes back into it.
        .shown(!player.paused)
        .on_press(|_: &mut Player| {})
        .el(&mut group);
    let glass = group.el(row().gap(8.0).child(play).child(next));

    // What stands before the glass in the view is what shows through it.
    let layer = || row().absolute(0.0, 0.0).w_full().h_full().center();
    let disc = el().size(224.0, 224.0).radius(112.0);
    el().w_full()
        .h_full()
        .fill(scheme.surface)
        .child(layer().child(disc.fill(scheme.tertiary_container)))
        .child(layer().child(glass))
}

fn main() {
    let _warming = rusty_glass::warm(); // The driver starts before the window asks for it.
    let window = AppSpec::new("Player", (480.0, 320.0), Player::default, view);
    App::new(window)
        .compositor(GlassCompositor::new(|player: &Player| &player.glass))
        .run();
}
```

`cargo run --example hello` runs it from this repository. Two more examples to look at and to copy
from:

| Command | Shows |
|---|---|
| `cargo run --example notes` | a whole small app: two panes, a menu, a message, settings |
| `cargo run --example gallery` | every component in one window, with all kinds of glass |

An app draws a picture of itself, without a window, when it is started with `-- --snap app.png`. Add
`--theme dark`, `--size 412x860`, `--text-scale 1.6` or `--prefer increase-contrast` to see it as
others will.

Glass takes some arithmetic in every frame. If your debug builds stutter, let Cargo optimise your
dependencies. They are compiled only once:

```toml
[profile.dev.package."*"]
opt-level = 2
```

`cargo doc --open` has the rest, with a list of [what to look at when no glass
shows](src/lib.rs). [ARCHITECTURE.md](ARCHITECTURE.md) says how it works inside.

## When glass, when Material

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/notes-dark.webp">
  <img src="assets/notes-light.webp" width="1200" alt="An app for notes. At the left a list of solid cards in soft violet and pink, with a row of three choices and a new note button of glass at its foot. At the right the open note, with a wide picture of hills at dusk, a title, text and two more pictures. A round button floats over the first picture and a small toolbar over the others.">
</picture>

The page, the cards, the text and the settings are Material's: solid, in the colours of the scheme.
Only what floats over them is glass, and there is little of it.

| Ask | Then |
|---|---|
| Does it navigate or act, and does content go on underneath? | glass |
| Is it there to be read, such as a card, a list or a dialog? | Material |
| Does it lie on glass? | Material, solid or a film, on a `Ground` |
| Is it the one action that matters? | glass in the accent, and only once |

[DESIGN.md](DESIGN.md) has the whole of it, with what to do, what not to do, and what Apple and
Google say.

## Components

<p>
  <img src="assets/window-light.webp" width="49%" alt="A window in the light theme: a wall of colourful covers, and over it a navigation rail, three segments, play controls, a toolbar with a slider, a dark message with Undo, and an open panel of glass with switches.">
  <img src="assets/window-dark.webp" width="49%" alt="The same window in the dark theme, with a menu open under its button at the top right and three actions above the floating button at the bottom right.">
</p>

Material 3 decides sizes, icons, type and colour roles. Glass takes the place of the container, with
its press, its light and its shadow. What lies on glass is solid or a film of ink, so there is never
glass on glass.

| Component | For |
|---|---|
| `Button`, `IconButton` | one action or one switch, in five sizes, of glass or on it |
| `ButtonGroup` | buttons side by side that give way to the one that is pressed, or that have the shape of one, as tools or as a choice |
| `SplitButton` | one action, and a menu of more of its kind beside it |
| `Fab`, `FabMenu` | the main action of a page, and a few more that come out of it |
| `Toolbar` | actions for what is on screen, with a floating button that can part from it |
| `NavigationBar`, `NavigationRail` | the places of an app, at the foot or at the side |
| `Badge` | news at a place or a button: a dot or a count on its icon |
| `Segments` | one of two to five choices |
| `SearchBar` | a field to search from, with room for an action at its end |
| `Menu` | a list of actions or choices that opens out of its button |
| `Snackbar` | a message that comes out of a bar, with one answer |
| `RadioGroup`, `Checkbox` | one of several, and each by itself, in a dialog, on a page or on glass |
| `Dialog` | a question or a few settings that come first, solid and over a scrim |
| `Slider`, `Switch` | a value or the place in a song, and on or off, on a bar of glass or a solid page |
| `Progress` | how far work is, or that it goes on, as a bar or a ring, straight or a wave, on glass or a solid page |
| `symbol` | an icon that goes over into the one that replaces it, on glass of your own |
| `tooltip` | the name of a button that has only a symbol |

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/parts-dark.webp">
  <img src="assets/parts-light.webp" width="904" alt="Four components of glass over colourful covers. Three connected buttons for the speed 1x, 1.5x and 2x, of which the middle one is on and round. A split button with Play and an arrow. A player bar with a pause button and a slider that is a wave up to its handle. A bar with a wavy line and a wavy ring for work that is going on.">
</picture>

Buttons that belong together can be `connected` to the shape of one, and with `choice` one of them is
on at any time. `Progress::wavy` and `Slider::wavy` have Material's wave. It lies straight under a
hand, while nothing runs, and where motion is reduced.

The app keeps what is chosen, open or shown, and the component draws it. The documentation of each
has an example. For anything that is not in the table, `Group::piece` makes glass of any size with
your own content.

## Materials

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/materials-dark.webp">
  <img src="assets/materials-light.webp" width="904" alt="Four pieces of glass over different pictures. Regular glass carries two lines of text, icon glass a symbol on each of two round buttons, clear glass a white heart, and prominent glass the words Play all in a strong tone.">
</picture>

| Glass | Carries | Least contrast, over anything | What is behind it |
|---|---|---|---|
| `Glass::regular` | text of any size | 4.5 to 1 | faint and sharp in a haze, bright and dark brought closer together |
| `Glass::icon` | a symbol | 3 to 1 | the same, with more of its range |
| `Glass::clear` | a bold white symbol over photos or video | 3 to 1 | sharp, only bright parts dimmed |
| `.prominent()` | the one action that matters | as before | mostly the tone of the glass |

The contrast is calculated for the worst picture there can be, not measured from the one that is
there. It holds for the next picture too.

Two colours need care on glass. For quieter text, `Env::ink_at` gives an ink that keeps the promise:
a theme's colour for secondary text is made for opaque surfaces. For the shade under a hovered row,
`Env::film` gives a thin layer that lets the glass through and never takes the words on it below
their contrast. `Env::fill` gives an opaque one.

## How much glass

One number for the window, `Env::strength`, goes from solid to clear. It can follow a slider in the
settings: a new value glides, and everything stays readable at every step.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/strength-dark.webp">
  <img src="assets/strength-light.webp" width="904" alt="The same two pieces of glass over branches and berries at five strengths. At 0 they are solid, at 0.25 frosted, at 0.5 a faint picture shows in a haze and is bent at the rim, and at 0.75 and 1 it grows sharp.">
</picture>

## Material 3

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/schemes-dark.webp">
  <img src="assets/schemes-light.webp" width="902" alt="One violet seed in six styles. Each tile is a page with round shapes in the colours of its scheme, a bar of glass with four symbols and a glass button in the accent. The styles are tonal spot, neutral, vibrant, expressive, content and monochrome.">
</picture>

A scheme grows from a seed, a style and a level of contrast. Its roles are opaque colours for the
page and tones for the glass above it:

```rust
use rune::Color;
use rusty_glass::material3::{Role, Seed, Style};

let seed = Seed::new(Color::srgb(0x006750a4)).style(Style::Vibrant);
let scheme = seed.scheme(true); // dark

let card = scheme.surface_container_low; // on the page
let bar = scheme.glass(); // over it
let button = scheme.glass_prominent(); // the accent, for the main action
let delete = scheme.fill(Role::Error).glass().prominent();
```

The colours are exactly those of Google's
[material-color-utilities](https://github.com/material-foundation/material-color-utilities), which a
test checks in 120 schemes. The rest of the module holds Material's published tokens:

| Item | What it holds |
|---|---|
| `type_scale` | fifteen styles, and the emphasized set |
| `shape` | corner radii, and the radius for a corner inside another |
| `MotionScheme` | the expressive and the standard springs |
| `Elevation`, `state` | shadows, and layers for hover, focus and press on opaque surfaces |
| `WindowClass` | what a layout does with its width: panes, how wide, and margins |

## Motion

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/motion-dark.webp">
  <img src="assets/motion-light.webp" width="904" alt="Five moments of one press. A round glass button grows longer, a second button swells out of its side, a neck joins the two for a moment, and they stand apart after half a second.">
</picture>

The app keeps one `bool` for each piece and passes it to `Piece::shown`. The `Stage` does the rest.
It steps every spring once a frame without running the view again. Any motion can turn round half
way, and carries its speed over.

- `behind` lets a piece come out of another one, joined to it on the way.
- `behind` with `opens` makes a menu: a drop leaves the button and spreads to a panel.
- `behind` with `unrolls` and `stagger` sends out rows one after the other.
- `quick` is for titles and messages, which must not be a scene of their own.

While two pieces are one drop, the colour of one runs softly into that of the other, and the edge
between them is there only once they part. The symbol on a button goes over into the next one: play
into pause, and the plus of a `FabMenu` into its cross.

Pressed glass grows, lights up from under the finger and leans after it. Its neighbours give way, and
the light goes on into them. The marker of a row of choices can be taken along by hand.

## Accessibility

- **Contrast** is part of the material: 4.5 to 1 under text and 3 to 1 under symbols, the least that
  [WCAG 2.2](https://www.w3.org/TR/WCAG22/#contrast-minimum) asks for, in every scheme and at every
  strength.
- **Reduced transparency** makes glass nearly solid. **Increased contrast** makes it solid, with an
  outline. **Reduced motion** lets pieces and markers fade where they stand. `Env::of`
  reads all three from the system, and they win over `Env::strength`.
- **Borders** around every piece are one switch, `Env::show_borders`, for people who want to see
  where a control ends. **Bright effects** are another, `Env::reduced_bright_effects`: a press does
  not flash.
- **The keyboard** reaches every button and choice. The focus ring has two strokes, light and dark,
  so one of them shows over any picture.
- **Screen readers** get a role and a name from every component, and from `Piece::label` for glass
  of your own.
- **Targets** are at least 48 points in every component, even where less can be seen.

## Performance

- At rest, glass asks for no frames: a still window draws nothing.
- While something moves, the view does not run again. Springs step once a frame, and what stands on
  the glass follows them through Rune's live values.
- A group costs one blur, over its own part of the window, and one draw. The less of the window is
  glass, the cheaper the frame.
- What is kept is bounded. Textures follow the size of the glass, and go when the window is hidden.
- `rusty_glass::warm()` starts the graphics device while the app still reads its files. A window
  that opens before the device is there shows its glass all the same, painted by the processor.

`cargo run --release --example bench` measures what glass adds to a frame, scene by scene. Compare
its numbers only with others from the same computer.

## What it asks of an app

- Pieces that can meet belong to one `Group`. Glass on glass has nothing left to show.
- Send a piece away with `shown(false)` and keep writing it. One that is left out is gone at once.
  Its room in the layout stays: use `absolute` where that is in the way. A `Menu` takes no more room
  than its button.
- Do not fade, blur or rotate a parent of a group. Rune then paints that parent on a surface of its
  own, with nothing behind the glass.

## Known limits

- Glass and what stands on it move together, one frame after the input that moves them.
- A group shows at most 16 pieces as glass. Any more are painted opaque.
- The heights of components are Material's and do not grow with the text in them. Hand the text size
  of the system to Rune's `Cx::zoom`, which enlarges everything together. A narrow window has fewer
  points then. Bars, choices and a search bar become as narrow as their parent, and the tools of a
  toolbar scroll. A slider keeps its `width` unless it `fills`, and below 48 points for each choice
  nothing gives way.
- Light glass stays light and dark glass dark, unless a piece or a button is told to turn with the
  page, with `adapts`. It learns how bright the page is a frame or two late, so a new one first
  stands there in its own glass. Where the app knows the colour behind, `Glass::suited` chooses at
  once.
- Without a GPU the glass has its colours, light and shadow, but does not bend or blur.
- Mesa's software renderer compiles the glass anew for every size a window has had, and keeps about a
  tenth of a megabyte for each.

## Checks

```sh
scripts/check.sh
```

runs the formatter, the linter, the documentation and all tests. Many of the tests draw without a
window and read the pixels back. [CONTRIBUTING.md](CONTRIBUTING.md) has more, and
[CHANGELOG.md](CHANGELOG.md) says what is new.

## Sources and thanks

- [Rune](https://github.com/anomalyco/rune), which it is built on.
- [Material 3](https://m3.material.io), with
  [material-color-utilities](https://github.com/material-foundation/material-color-utilities) for
  the colours and
  [Compose](https://github.com/androidx/androidx/tree/androidx-main/compose/material3) for the
  tokens.
- Apple's [Human Interface
  Guidelines](https://developer.apple.com/design/human-interface-guidelines/materials) and [Meet
  Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/219/) for where glass belongs and
  how it behaves. The optics and the code are this project's own.
- M. Bjørge, *Bandwidth-Efficient Rendering*, for the blur, and [Inigo
  Quilez](https://iquilezles.org/articles/smin/) for the smooth minimum that the joins begin with.

## Licence

[MIT](LICENSE). The colour rules in two files follow material-color-utilities and stay under the
Apache License 2.0. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) has the details, and an app has
to pass it on.

Rusty Glass is an independent project. It is not affiliated with, endorsed by or sponsored by Apple
or Google. Their names, and those of Liquid Glass and Material 3, are used here only to say what the
project follows. All trademarks belong to their owners.
