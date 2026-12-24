//! Material 3 and glass in one window, over a wall of pictures. All colours come from one seed.
//!
//! `cargo run --example gallery`
//!
//! Keys: `d` dark and light, `s` the next seed, `m` reduced motion, `t` reduced transparency,
//! `c` more contrast, `l` leaves instead of covers, `-` and `=` less and more glass.
//!
//! Pictures without a window: `cargo run --example gallery -- --snap light.png --scene light
//! --scale 2`. `--list-scenes` names the scenes, and `--size 412x860` makes the window of a phone.

mod covers;
mod icons;
mod leaves;
mod parts;
mod wall;

use rune::{App, AppSpec, Color, Cx, El, Key, KeyEvent, Tx};
use rusty_glass::material3::{Seed, WindowClass};
use rusty_glass::{Edge, Env, GlassCompositor, Stage, scroll_edge};

use wall::{Pictures, Wall};

/// Seeds to choose from.
const SEEDS: [(u32, &str); 5] = [
    (0x0067_50a4, "Violet"),
    (0x0000_6c84, "Lagoon"),
    (0x0038_6a20, "Moss"),
    (0x00b3_3b15, "Rust"),
    (0x00a8_2f6b, "Berry"),
];

#[expect(
    clippy::struct_excessive_bools,
    reason = "every one is a switch of the window"
)]
struct State {
    glass: Stage,
    pictures: Pictures,
    wall: Wall,
    seed: usize,
    dark: bool,
    still: bool,
    solid: bool,
    contrast: bool,
    borders: bool,
    strength: f32,
    place: usize,
    span: usize,
    volume: f32,
    playing: bool,
    liked: bool,
    rated: bool,
    more: bool,
    create: bool,
    told: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            glass: Stage::new(),
            pictures: Pictures::new(),
            wall: Wall::Covers,
            seed: 0,
            dark: false,
            still: false,
            solid: false,
            contrast: false,
            borders: false,
            strength: 0.5,
            place: 0,
            span: 0,
            volume: 0.6,
            playing: true,
            liked: true,
            rated: false,
            more: false,
            create: false,
            told: false,
        }
    }
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let width = cx.window_width();
    let (seed, _) = SEEDS.get(state.seed).copied().unwrap_or_default();
    let more = state.contrast || cx.system_increased_contrast();
    let scheme = Seed::new(Color::srgb(seed))
        .contrast(if more { 1.0 } else { 0.0 })
        .scheme(state.dark);
    let mut env = Env::of(cx, scheme.on_surface);
    env.reduced_motion |= state.still;
    env.reduced_transparency |= state.solid;
    env.increased_contrast |= state.contrast;
    env.show_borders |= state.borders;
    env.strength = state.strength;
    state.glass.set_env(env);

    let window = rune::el()
        .w_full()
        .h_full()
        .fill(scheme.surface)
        .child(wall::wall(state.wall, &state.pictures, width))
        .child(scroll_edge(Edge::Top, scheme.surface, 88.0, 24.0));
    let foot = || {
        rune::row()
            .pin(Some(0.0), None, Some(0.0), Some(24.0))
            .justify_center()
    };
    let end = |top, bottom| rune::row().pin(None, top, Some(24.0), bottom);
    if WindowClass::of(width) == WindowClass::Compact {
        return window
            .child(foot().child(parts::bar(state, &scheme)))
            .child(
                rune::row()
                    .pin(Some(0.0), Some(320.0), Some(0.0), None)
                    .justify_center()
                    .child(parts::transport(state, &scheme)),
            )
            .child(
                rune::row()
                    .absolute(16.0, 28.0)
                    .child(parts::spans(state, &scheme)),
            )
            .child(end(Some(24.0), None).child(parts::more(state, &scheme)))
            // It makes way for the message.
            .child(
                end(None, Some(if state.told { 168.0 } else { 112.0 }))
                    .child(parts::create(state, &scheme)),
            );
    }
    window
        .child(
            rune::col()
                .pin(Some(24.0), Some(0.0), None, Some(0.0))
                .justify_center()
                .child(parts::rail(state, &scheme)),
        )
        .child(
            rune::row()
                .pin(Some(0.0), Some(24.0), Some(0.0), None)
                .justify_center()
                .child(parts::spans(state, &scheme)),
        )
        .child(end(Some(24.0), None).child(parts::more(state, &scheme)))
        .child(
            rune::row()
                .absolute(560.0, 292.0)
                .child(parts::transport(state, &scheme)),
        )
        .child(
            rune::row()
                .absolute(156.0, 156.0)
                .child(parts::expand(state, &scheme)),
        )
        .child(
            rune::row()
                .pin(Some(136.0), None, None, Some(24.0))
                .child(parts::appearance(state, &scheme)),
        )
        .child(
            rune::row()
                .pin(Some(488.0), None, None, Some(24.0))
                .child(parts::tools(state, &scheme)),
        )
        .child(end(None, Some(24.0)).child(parts::create(state, &scheme)))
}

fn key(state: &mut State, event: &KeyEvent, _: &mut Tx) -> bool {
    let Key::Text(text) = &event.key else {
        return false;
    };
    match text.as_str() {
        "d" => state.dark = !state.dark,
        "s" => state.seed = (state.seed + 1) % SEEDS.len(),
        "m" => state.still = !state.still,
        "t" => state.solid = !state.solid,
        "c" => state.contrast = !state.contrast,
        "-" => state.strength = (state.strength - 0.05).max(0.0),
        "=" | "+" => state.strength = (state.strength + 0.05).min(1.0),
        "l" => {
            state.wall = match state.wall {
                Wall::Leaves => Wall::Covers,
                Wall::Covers | Wall::Plain(_) => Wall::Leaves,
            };
        }
        _ => return false,
    }
    true
}

/// Everything that opens is open.
fn open(state: &mut State) {
    state.more = true;
    state.create = true;
    state.told = true;
    state.place = 2;
    state.span = 1;
}

fn main() {
    App::new(AppSpec::<State> {
        on_key: Some(key),
        scenes: &[
            ("light", |_| {}),
            ("dark", |s| s.dark = true),
            ("light-open", open),
            ("dark-open", |s| {
                open(s);
                s.dark = true;
            }),
            ("light-leaves", |s| {
                open(s);
                s.wall = Wall::Leaves;
                s.seed = 2;
            }),
            ("dark-leaves", |s| {
                open(s);
                s.wall = Wall::Leaves;
                s.dark = true;
                s.seed = 3;
            }),
            ("light-solid", |s| {
                open(s);
                s.strength = 0.0;
            }),
            ("dark-solid", |s| {
                open(s);
                s.strength = 0.0;
                s.dark = true;
            }),
            ("light-full", |s| {
                open(s);
                s.strength = 1.0;
                s.seed = 1;
            }),
            ("dark-full", |s| {
                open(s);
                s.strength = 1.0;
                s.dark = true;
                s.seed = 4;
            }),
            ("white", |s| {
                open(s);
                s.wall = Wall::Plain(1.0);
            }),
            ("black", |s| {
                open(s);
                s.wall = Wall::Plain(0.0);
                s.dark = true;
            }),
            ("light-contrast", |s| {
                open(s);
                s.contrast = true;
            }),
            ("dark-contrast", |s| {
                open(s);
                s.contrast = true;
                s.dark = true;
            }),
            ("dark-borders", |s| {
                open(s);
                s.borders = true;
                s.dark = true;
            }),
            ("transparency", |s| {
                open(s);
                s.solid = true;
            }),
        ],
        ..AppSpec::new("rusty-glass", (1200.0, 800.0), State::default, view)
    })
    .compositor(GlassCompositor::new(|state: &State| &state.glass))
    .run();
}
