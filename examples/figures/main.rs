//! The pictures of the README, drawn by the crate itself.
//!
//! `cargo run --example figures -- <directory> [figure]`
//!
//! It opens no window. Each figure is written twice as a PNG at two pixels to a point, on the page
//! colours of GitHub's light and dark theme. `scripts/pictures.sh` runs it and packs the result.
//! Everything in the pictures is computed here or in the gallery, so they are free of anyone
//! else's rights.

#[path = "../gallery/covers.rs"]
mod covers;
#[path = "../gallery/icons.rs"]
#[expect(
    dead_code,
    reason = "drawn for the gallery, and not all are in a figure"
)]
mod icons;
#[path = "../gallery/leaves.rs"]
mod leaves;

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
use rune::{App, AppSpec, Color, Cx, El, FramePixels, Pixels, SurfaceFit, TextStyle, col, el, row};
use rusty_glass::components::{
    Button, ButtonGroup, IconButton, Progress, Size, Slider, SplitButton, Toolbar,
};
use rusty_glass::material3::{Role, Scheme, Seed, Style, shape, type_scale};
use rusty_glass::{Env, Glass, GlassCompositor, Group, Stage};

type Result<T> = std::result::Result<T, String>;

/// Pixels to a point.
const SCALE: f32 = 2.0;
/// Points between two tiles, and between a tile and its words.
const GAP: f32 = 16.0;
const SEED: u32 = 0x0067_50a4;

/// What a tile shows.
#[derive(Clone, Copy)]
enum Subject {
    /// Text and a symbol on glass of this strength.
    Strength(f32),
    Regular,
    Icon,
    Clear,
    Prominent,
    /// A button this many frames after a press called a second one out from behind it.
    Leaving(u32),
    /// Three buttons with the shape of one, as a choice.
    Connected,
    /// One button with a second one for more of its kind.
    Split,
    /// The place in a song that plays.
    Song,
    /// Work that goes on, as a bar and as a ring.
    Work,
    /// A page and its glass in this style.
    Scheme(Style),
}

struct Figure {
    name: &'static str,
    columns: usize,
    /// Size of a tile.
    size: (f32, f32),
    /// Subject, title, and what is said about it.
    tiles: &'static [(Subject, &'static str, &'static str)],
}

const FIGURES: [Figure; 5] = [
    Figure {
        name: "strength",
        columns: 5,
        size: (168.0, 208.0),
        tiles: &[
            (Subject::Strength(0.0), "0", "Solid"),
            (Subject::Strength(0.25), "0.25", "Frosted"),
            (Subject::Strength(0.5), "0.5", "Liquid, the default"),
            (Subject::Strength(0.75), "0.75", "Clearer"),
            (Subject::Strength(1.0), "1", "Clearest"),
        ],
    },
    Figure {
        name: "materials",
        columns: 4,
        size: (214.0, 168.0),
        tiles: &[
            (Subject::Regular, "Regular", "Text of any size"),
            (Subject::Icon, "Icon", "One symbol"),
            (Subject::Clear, "Clear", "A bold symbol over media"),
            (Subject::Prominent, "Prominent", "The one main action"),
        ],
    },
    Figure {
        name: "parts",
        columns: 2,
        size: (444.0, 136.0),
        tiles: &[
            (Subject::Connected, "ButtonGroup", "Connected, as a choice"),
            (
                Subject::Split,
                "SplitButton",
                "One action, and more like it",
            ),
            (Subject::Song, "Slider", "A wave while the song plays"),
            (Subject::Work, "Progress", "A wave as a bar and a ring"),
        ],
    },
    Figure {
        name: "motion",
        columns: 5,
        size: (168.0, 128.0),
        tiles: &[
            (Subject::Leaving(2), "33 ms", ""),
            (Subject::Leaving(10), "167 ms", ""),
            (Subject::Leaving(17), "283 ms", ""),
            (Subject::Leaving(21), "350 ms", ""),
            (Subject::Leaving(30), "500 ms", ""),
        ],
    },
    Figure {
        name: "schemes",
        columns: 3,
        size: (290.0, 176.0),
        tiles: &[
            (
                Subject::Scheme(Style::TonalSpot),
                "Tonal spot",
                "Calm, Material's default",
            ),
            (Subject::Scheme(Style::Neutral), "Neutral", "Close to grey"),
            (
                Subject::Scheme(Style::Vibrant),
                "Vibrant",
                "Strong colour everywhere",
            ),
            (
                Subject::Scheme(Style::Expressive),
                "Expressive",
                "Accents on other hues",
            ),
            (
                Subject::Scheme(Style::Content),
                "Content",
                "Keeps the seed itself",
            ),
            (
                Subject::Scheme(Style::Monochrome),
                "Monochrome",
                "Greys alone",
            ),
        ],
    },
];

/// What lies behind the glass. Computed once, which takes longer than all the drawing.
#[derive(Clone)]
struct Pictures {
    covers: Vec<Pixels>,
    leaves: Pixels,
}

/// The window of one tile.
struct Tile {
    glass: Stage,
    pictures: Option<Pictures>,
    subject: Subject,
    dark: bool,
    out: bool,
}

impl Default for Tile {
    fn default() -> Self {
        Self {
            glass: Stage::new(),
            pictures: None,
            subject: Subject::Regular,
            dark: false,
            out: false,
        }
    }
}

impl Tile {
    fn scheme(&self) -> Scheme {
        let style = match self.subject {
            Subject::Scheme(style) => style,
            _ => Style::TonalSpot,
        };
        Seed::new(Color::srgb(SEED)).style(style).scheme(self.dark)
    }

    /// What is behind the glass.
    fn ground(&self, scheme: &Scheme) -> El {
        let area = el().absolute(0.0, 0.0).w_full().h_full();
        let Some(pictures) = &self.pictures else {
            return area;
        };
        let cover = match self.subject {
            Subject::Scheme(_) => return page(scheme),
            Subject::Strength(_) | Subject::Regular => {
                // A part of it, about as large as in a window.
                let leaves = area.absolute(-330.0, -40.0).size(672.0, 420.0);
                return leaves.pixels_fit(&pictures.leaves, SurfaceFit::Fill);
            }
            Subject::Icon | Subject::Song => 4,
            Subject::Prominent | Subject::Work => 9,
            Subject::Clear | Subject::Leaving(_) | Subject::Connected => 2,
            Subject::Split => 6,
        };
        match pictures.covers.get(cover) {
            Some(picture) => area.pixels_fit(picture, SurfaceFit::Fill),
            None => area,
        }
    }
}

/// A page of Material's opaque parts: a card, and the containers of the three accents.
fn page(scheme: &Scheme) -> El {
    let blob = |role: Role, size: f32, x: f32, y: f32| {
        let fill = scheme.fill(role).color;
        el().absolute(x, y)
            .size(size, size)
            .radius(size * 0.5)
            .fill(fill)
    };
    let words = col()
        .absolute(20.0, 16.0)
        .child(
            rune::text("Library")
                .font(type_scale::TITLE_LARGE)
                .color(scheme.on_surface),
        )
        .child(
            rune::text("12 albums")
                .font(type_scale::BODY_MEDIUM)
                .color(scheme.on_surface_variant),
        );
    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(scheme.surface_container)
        .child(blob(Role::PrimaryContainer, 128.0, 30.0, 76.0))
        .child(blob(Role::Tertiary, 88.0, 118.0, 58.0))
        .child(blob(Role::SecondaryContainer, 148.0, 178.0, 62.0))
        .child(blob(Role::Primary, 56.0, 214.0, 30.0))
        .child(words)
}

fn words(name: &'static str) -> El {
    rune::text(name).font(type_scale::LABEL_LARGE_EMPHASIZED)
}

/// The glass of a tile, laid out in the group.
fn pieces(tile: &Tile, scheme: &Scheme, env: &Env, group: &mut Group) -> El {
    let regular = scheme.glass();
    let icon = scheme.glass_icon();
    match tile.subject {
        Subject::Strength(_) => {
            let text = group.piece("text", regular).size(136.0, 48.0).pill();
            let text = text.inked(words("Now playing")).el();
            let sign = group.piece("sign", icon).size(136.0, 96.0).radius(32.0);
            col()
                .gap(GAP)
                .child(text)
                .child(sign.inked(rune::icon(&icons::PAUSE, 32.0)).el())
        }
        Subject::Regular => {
            let quiet = env.ink_at(&regular, 0.7);
            let card = group.piece("card", regular).size(174.0, 80.0).radius(28.0);
            let ink = card.ink();
            let lines = col()
                .gap(4.0)
                .child(words("Morning light").live_text_color(&ink))
                .child(
                    rune::text("A quieter second line")
                        .font(type_scale::BODY_SMALL)
                        .color(quiet),
                );
            row().child(card.child(lines).el())
        }
        Subject::Icon => row().gap(8.0).children([
            sign(group, "back", icon, &icons::BACK),
            sign(group, "next", icon, &icons::NEXT),
        ]),
        Subject::Clear => {
            let heart = group
                .piece("heart", Glass::clear())
                .size(112.0, 80.0)
                .pill();
            row().child(heart.inked(rune::icon(&icons::HEART, 32.0)).el())
        }
        Subject::Prominent => {
            let main = group.piece("main", scheme.glass_prominent());
            row().child(main.size(136.0, 64.0).pill().inked(words("Play all")).el())
        }
        Subject::Leaving(_) => {
            let play = group
                .piece("play", scheme.glass_icon())
                .size(80.0, 72.0)
                .radius(24.0)
                .inked(rune::icon(&icons::PAUSE, 28.0))
                .el();
            let next = group
                .piece("next", icon)
                .size(52.0, 72.0)
                .pill()
                .behind("play")
                .shown(tile.out)
                .inked(rune::icon(&icons::NEXT, 24.0))
                .el();
            row().gap(8.0).child(play).child(next)
        }
        Subject::Connected | Subject::Split | Subject::Song | Subject::Work => {
            row().child(component(tile.subject, scheme, group))
        }
        Subject::Scheme(_) => {
            let bar = group.piece("bar", regular).size(178.0, 56.0).pill();
            let ink = bar.ink();
            let tools = [&icons::LIST, &icons::DISC, &icons::HEART, &icons::MORE];
            let tools = tools.map(|sign| rune::icon(sign, 22.0).live_text_color(&ink));
            let bar = bar.child(row().gap(18.0).children(tools)).el();
            let main = group
                // As a button of the components has it: enough of the accent to know it by.
                .piece("main", scheme.glass_prominent())
                .size(56.0, 56.0)
                .radius(shape::LARGE_INCREASED);
            row()
                .gap(8.0)
                .child(bar)
                .child(main.inked(rune::icon(&icons::PLUS, 24.0)).el())
        }
    }
}

/// A component as an app has it. Nobody presses it here.
fn component(subject: Subject, scheme: &Scheme, group: &mut Group) -> El {
    let nothing = |_: &mut Tile| {};
    match subject {
        Subject::Connected => {
            let speeds = ButtonGroup::new("Speed")
                .size(Size::Medium)
                .connected()
                .choice();
            let speeds = ["1x", "1.5x", "2x"].into_iter().fold(speeds, |all, speed| {
                let button = Button::new(scheme, speed, speed).checked(speed == "1.5x");
                all.button(button.on_press(nothing))
            });
            speeds.el(group)
        }
        Subject::Split => SplitButton::new(scheme, "play", "Play", "More ways to play")
            .icon(&icons::PLAY)
            .size(Size::Medium)
            .color(Role::Primary)
            .on_press(nothing)
            .on_more(nothing)
            .el(group),
        Subject::Song => {
            let pause = IconButton::new(scheme, "pause", &icons::PAUSE, "Pause").on_press(nothing);
            let place = Slider::new("place", "Place in the song", 0.6)
                .width(220.0)
                .wavy(true)
                .on_change(|_: &mut Tile, _, _| {});
            Toolbar::new(scheme, "player", "Player")
                .item(pause)
                .child(|ground| row().px(8.0).child(place.on(ground)))
                .el(group)
        }
        _ => {
            let line = Progress::linear("line", "Download").value(0.6).size(200.0);
            let ring = Progress::circular("ring", "Download").value(0.6);
            Toolbar::new(scheme, "work", "Download")
                .child(|ground| row().px(8.0).child(line.wavy().on(ground)))
                .child(|ground| ring.wavy().on(ground))
                .el(group)
        }
    }
}

fn sign(group: &mut Group, key: &str, glass: Glass, sign: &'static rune::Icon) -> El {
    let piece = group.piece(key, glass).size(72.0, 72.0).pill();
    piece.inked(rune::icon(sign, 28.0)).el()
}

fn tile_view(tile: &Tile, cx: &mut Cx<Tile>) -> El {
    let scheme = tile.scheme();
    let mut env = Env::of(cx, scheme.on_surface);
    if let Subject::Strength(strength) = tile.subject {
        env.strength = strength;
    }
    tile.glass.set_env(env);
    let mut group = tile.glass.group("glass");
    let pieces = pieces(tile, &scheme, &env, &mut group);
    let place = el().absolute(0.0, 0.0).w_full().h_full().center();
    let place = match tile.subject {
        // The bar floats at the foot of its page.
        Subject::Scheme(_) => place.pt(88.0),
        _ => place,
    };
    el().w_full()
        .h_full()
        .child(tile.ground(&scheme))
        .child(place.child(group.el(pieces)))
}

fn config(dark: bool) -> HeadlessStepperConfig {
    HeadlessStepperConfig::default()
        .scale(SCALE)
        .dark(dark)
        .gpu_timestamps(false)
}

fn read<S: 'static>(stepper: &mut HeadlessStepper<S>) -> Result<FramePixels> {
    let frame = stepper.read_rgba_buffer()?;
    Ok(FramePixels {
        width: frame.width,
        height: frame.height,
        scale: SCALE,
        rgba: Arc::from(frame.bytes),
    })
}

fn draw_tile(
    subject: Subject,
    pictures: &Pictures,
    size: (f32, f32),
    dark: bool,
) -> Result<Pixels> {
    let app = App::new(AppSpec::new("tile", size, Tile::default, tile_view))
        .compositor(GlassCompositor::new(|tile: &Tile| &tile.glass));
    let mut stepper = app.headless_stepper(config(dark))?;
    let pictures = pictures.clone();
    stepper.update(|tile, _| {
        tile.subject = subject;
        tile.pictures = Some(pictures);
        tile.dark = dark;
    });
    for _ in 0..3 {
        stepper.step_frame()?;
    }
    stepper.runtime_mut().state.glass.settle();
    stepper.step_frame()?;
    if matches!(subject, Subject::Song | Subject::Work) {
        // A wave rises from a straight line.
        for _ in 0..90 {
            stepper.step_frame()?;
        }
    }
    if let Subject::Leaving(frames) = subject {
        stepper.update(|tile, _| tile.out = true);
        for _ in 0..frames {
            stepper.step_frame()?;
        }
    }
    let picture = read(&mut stepper)?;
    Ok(Pixels::from_rgba(
        picture.width,
        picture.height,
        picture.rgba.to_vec(),
    ))
}

/// The finished figure: tiles in rows, each with its words under it.
#[derive(Default)]
struct Sheet {
    dark: bool,
    columns: usize,
    size: (f32, f32),
    tiles: Vec<(Pixels, &'static str, &'static str)>,
}

/// Height of the words under a tile.
fn caption(figure: &Figure) -> f32 {
    let both = figure.tiles.iter().any(|(_, _, about)| !about.is_empty());
    if both { 52.0 } else { 32.0 }
}

fn sheet_view(sheet: &Sheet, _: &mut Cx<Sheet>) -> El {
    // GitHub's page, its ink and its quiet ink.
    let [ground, ink, quiet] = if sheet.dark {
        [0x000d_1117, 0x00f0_f6fc, 0x0091_98a1]
    } else {
        [0x00ff_ffff, 0x001f_2328, 0x0059_636e]
    }
    .map(Color::srgb);
    let (width, height) = sheet.size;
    let tile = |(picture, title, about): &(Pixels, &'static str, &'static str)| {
        let mut words = col().w(width).pt(10.0).items_center().child(
            rune::text(*title)
                .font(TextStyle::new(14.0, 600.0).lh(20.0))
                .color(ink),
        );
        if !about.is_empty() {
            let line = rune::text(*about).font(TextStyle::new(13.0, 400.0).lh(18.0));
            words = words.child(line.color(quiet));
        }
        let picture = el()
            .size(width, height)
            .radius(shape::EXTRA_LARGE)
            .pixels_fit(picture, SurfaceFit::Fill);
        col().child(picture).child(words)
    };
    let rows = sheet.tiles.chunks(sheet.columns.max(1));
    let rows = rows.map(|tiles| row().gap(GAP).children(tiles.iter().map(tile)));
    col().w_full().h_full().fill(ground).gap(GAP).children(rows)
}

#[expect(clippy::cast_precision_loss, reason = "a few tiles")]
fn draw(figure: &Figure, pictures: &Pictures, dark: bool) -> Result<FramePixels> {
    let (width, height) = figure.size;
    let columns = figure.columns as f32;
    let rows = figure.tiles.len().div_ceil(figure.columns) as f32;
    let window = (
        columns * (width + GAP) - GAP,
        rows * (height + caption(figure) + GAP) - GAP,
    );
    let mut tiles = Vec::new();
    for (subject, title, about) in figure.tiles {
        tiles.push((
            draw_tile(*subject, pictures, figure.size, dark)?,
            *title,
            *about,
        ));
    }
    let app = App::new(AppSpec::new("sheet", window, Sheet::default, sheet_view));
    let mut stepper = app.headless_stepper(config(dark))?;
    let (columns, size) = (figure.columns, figure.size);
    stepper.update(|sheet, _| {
        *sheet = Sheet {
            dark,
            columns,
            size,
            tiles,
        };
    });
    for _ in 0..3 {
        stepper.step_frame()?;
    }
    read(&mut stepper)
}

fn main() -> io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let Some(folder) = arguments.next() else {
        return Err(io::Error::other("name a directory for the pictures"));
    };
    let only = arguments.next();
    fs::create_dir_all(&folder)?;
    let pictures = Pictures {
        covers: covers::all(),
        leaves: leaves::picture(),
    };
    for figure in &FIGURES {
        if only.as_ref().is_some_and(|name| name != figure.name) {
            continue;
        }
        for (theme, dark) in [("light", false), ("dark", true)] {
            let picture = draw(figure, &pictures, dark).map_err(io::Error::other)?;
            let png = picture
                .to_png()
                .ok_or_else(|| io::Error::other("no pixels"))?;
            let name = format!("{}-{theme}.png", figure.name);
            fs::write(Path::new(&folder).join(name), png)?;
        }
    }
    Ok(())
}
