//! The pictures of the README, drawn by the crate itself.
//!
//! `cargo run --example figures -- <directory> [figure]`
//!
//! It opens no window. Each figure is written twice as a PNG at two pixels to a point, with the inks
//! of GitHub's light and dark theme and nothing behind it. `film` is a directory of frames for each
//! theme. What is called `shot-….png` in the directory gets the same round corners, and loses the
//! first part of its name. `scripts/pictures.sh` runs it and packs the result.
//! Everything in the pictures is computed here or in the gallery, so they are free of anyone
//! else's rights.

#[path = "../gallery/covers.rs"]
mod covers;
#[path = "../gallery/dunes.rs"]
mod dunes;
mod film;
mod hero;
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
use rune::{
    App, AppSpec, Color, Cx, El, FramePixels, Pixels, SurfaceFit, TextEdit, TextStyle, col, el, row,
};
use rusty_glass::components::{
    Badge, Button, ButtonGroup, Checkbox, Fab, IconButton, NavigationBar, Progress, SearchBar,
    Size, Slider, Snackbar, SplitButton, Switch, Toolbar,
};
use rusty_glass::material3::{Role, Scheme, Seed, Style, shape, type_scale};
use rusty_glass::{Env, Glass, GlassCompositor, Group, Stage};

use film::Film;
use hero::Hero;

type Result<T> = std::result::Result<T, String>;

/// Pixels to a point.
const SCALE: f32 = 2.0;
/// The same in the film.
const FILM_SCALE: f32 = 1.5;
/// Points between two tiles, and between a tile and its words.
const GAP: f32 = 16.0;
const SEED: u32 = 0x0067_50a4;
/// What is over the dunes has the warmth of the sand.
const RUST: u32 = 0x00b3_5a33;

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
    /// A component by itself.
    Part(Part),
    /// A page and its glass in this style.
    Scheme(Style),
}

/// The components of a figure.
#[derive(Clone, Copy)]
enum Part {
    Speeds,
    Split,
    Choices,
    Song,
    Work,
    Search,
    Places,
    Message,
    Tools,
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
        columns: 3,
        size: (290.0, 144.0),
        tiles: &[
            (
                Subject::Part(Part::Speeds),
                "ButtonGroup",
                "Connected, as a choice",
            ),
            (
                Subject::Part(Part::Split),
                "SplitButton",
                "One action, and more like it",
            ),
            (
                Subject::Part(Part::Choices),
                "Switch, Checkbox",
                "On a bar of glass",
            ),
            (
                Subject::Part(Part::Song),
                "Slider",
                "A wave while the song plays",
            ),
            (Subject::Part(Part::Work), "Progress", "A bar and a ring"),
            (
                Subject::Part(Part::Search),
                "SearchBar",
                "A field over what it finds",
            ),
            (
                Subject::Part(Part::Places),
                "NavigationBar",
                "The places of an app",
            ),
            (
                Subject::Part(Part::Message),
                "Snackbar",
                "A message with one answer",
            ),
            (
                Subject::Part(Part::Tools),
                "Toolbar, Fab",
                "Tools, and the main action",
            ),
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
    /// By day and by night.
    dunes: [Pixels; 2],
}

/// The window of one tile.
struct Tile {
    glass: Stage,
    pictures: Option<Pictures>,
    subject: Subject,
    dark: bool,
    out: bool,
    words: TextEdit,
}

impl Default for Tile {
    fn default() -> Self {
        Self {
            glass: Stage::new(),
            pictures: None,
            subject: Subject::Regular,
            dark: false,
            out: false,
            words: TextEdit::default(),
        }
    }
}

impl Tile {
    fn scheme(&self) -> Scheme {
        let style = match self.subject {
            Subject::Scheme(style) => style,
            _ => Style::TonalSpot,
        };
        let seed = match self.subject {
            Subject::Leaving(_) | Subject::Part(Part::Speeds | Part::Tools) => RUST,
            _ => SEED,
        };
        Seed::new(Color::srgb(seed)).style(style).scheme(self.dark)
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
            Subject::Leaving(_) | Subject::Part(Part::Speeds | Part::Tools) => {
                // About as much of them as in the picture at the head.
                let dunes = area.absolute(-300.0, -120.0).size(720.0, 312.0);
                let [day, night] = &pictures.dunes;
                let picture = if self.dark { night } else { day };
                return dunes.pixels_fit(picture, SurfaceFit::Fill);
            }
            Subject::Icon | Subject::Part(Part::Song) => 4,
            Subject::Prominent | Subject::Part(Part::Work) => 9,
            Subject::Clear => 2,
            Subject::Part(Part::Split) => 6,
            Subject::Part(Part::Choices) => 1,
            Subject::Part(Part::Search) => 11,
            Subject::Part(Part::Places) => 0,
            Subject::Part(Part::Message) => 10,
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
        Subject::Part(part) => row().child(component(part, &tile.words, scheme, group)),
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
fn component(part: Part, words: &TextEdit, scheme: &Scheme, group: &mut Group) -> El {
    let nothing = |_: &mut Tile| {};
    let tool = |key, sign, name| IconButton::new(scheme, key, sign, name).on_press(nothing);
    match part {
        Part::Speeds => {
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
        Part::Split => SplitButton::new(scheme, "play", "Play", "More ways to play")
            .icon(&icons::PLAY)
            .size(Size::Medium)
            .color(Role::Primary)
            .on_press(nothing)
            .on_more(nothing)
            .el(group),
        Part::Choices => {
            let on = Switch::new("on", "Shuffle", true).on_press(nothing);
            let off = Switch::new("off", "Repeat", false).on_press(nothing);
            let mark = Checkbox::new("mark", "Mix", true).on_press(nothing);
            Toolbar::new(scheme, "choices", "Options")
                .child(|ground| {
                    let parts = [on.on(ground), off.on(ground), mark.on(ground)];
                    row().items_center().px(8.0).gap(8.0).children(parts)
                })
                .el(group)
        }
        Part::Song => {
            let place = Slider::new("place", "Place in the song", 0.6)
                .width(150.0)
                .wavy(true)
                .on_change(|_: &mut Tile, _, _| {});
            Toolbar::new(scheme, "player", "Player")
                .item(tool("pause", &icons::PAUSE, "Pause"))
                .child(|ground| row().px(8.0).child(place.on(ground)))
                .el(group)
        }
        Part::Work => {
            let line = Progress::linear("line", "Download").value(0.6).size(140.0);
            let ring = Progress::circular("ring", "Download").value(0.6);
            Toolbar::new(scheme, "work", "Download")
                .child(|ground| row().px(8.0).child(line.wavy().on(ground)))
                .child(|ground| ring.wavy().on(ground))
                .el(group)
        }
        Part::Search => SearchBar::new(scheme, "search", "Search in music", words)
            .width(248.0)
            .on_edit(|tile: &mut Tile| &mut tile.words)
            .el(group),
        Part::Places => NavigationBar::new(scheme, "places", "Places", 0)
            .item(&icons::HOME_LINE, &icons::HOME, "Home")
            .item(&icons::DISC_LINE, &icons::DISC, "Albums")
            .badge(Badge::count(3, "3 new"))
            .item(&icons::PERSON_LINE, &icons::PERSON, "You")
            .on_choose(group, |_: &mut Tile, _, _| {}),
        Part::Message => Snackbar::new(scheme, "message", "Added", true)
            .width(248.0)
            .action("Undo", nothing)
            .dismiss("Dismiss", nothing)
            .el(group),
        Part::Tools => Toolbar::new(scheme, "tools", "Song")
            .item(tool("like", &icons::HEART, "Like").checked(true))
            .item(tool("rate", &icons::STAR_LINE, "Rate"))
            .item(tool("queue", &icons::LIST, "Queue"))
            .action(
                Fab::new(scheme, "add", &icons::PLUS, "Add").on_press(nothing),
                true,
            )
            .el(group),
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
    if matches!(subject, Subject::Part(Part::Song | Part::Work)) {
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
    /// Behind it all is white instead of black.
    white: bool,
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
    let ground = if sheet.white {
        Color::WHITE
    } else {
        Color::BLACK
    };
    // GitHub's ink and its quiet ink.
    let [ink, quiet] = if sheet.dark {
        [0x00f0_f6fc, 0x0091_98a1]
    } else {
        [0x001f_2328, 0x0059_636e]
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
            white: false,
            columns,
            size,
            tiles,
        };
    });
    let mut on = |white: bool| {
        stepper.update(|sheet, _| sheet.white = white);
        for _ in 0..3 {
            stepper.step_frame()?;
        }
        read(&mut stepper)
    };
    let (black, white) = (on(false)?, on(true)?);
    Ok(cut_out(&black, &white))
}

/// The same picture over black and over white, without either.
fn cut_out(black: &FramePixels, white: &FramePixels) -> FramePixels {
    let pixels = black.rgba.as_chunks::<4>().0;
    let others = white.rgba.as_chunks::<4>().0;
    let rgba: Vec<u8> = pixels
        .iter()
        .zip(others)
        .flat_map(|([r, g, b, _], [_, other, _, _])| {
            let alpha = 255 - other.saturating_sub(*g);
            let full = u16::from(alpha.max(1));
            let [r, g, b] = [r, g, b].map(|v| {
                let v = (u16::from(*v) * 255 + full / 2) / full;
                u8::try_from(v).unwrap_or(u8::MAX)
            });
            [r, g, b, alpha]
        })
        .collect();
    FramePixels {
        rgba: rgba.into(),
        ..black.clone()
    }
}

/// Corners as round as those of the tiles, and a fine line, without which a light window has no end
/// on a light page.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "pixels of a picture, and shares of a byte"
)]
fn round(picture: &FramePixels) -> FramePixels {
    let radius = shape::EXTRA_LARGE * picture.scale;
    let [wide, high] = [picture.width, picture.height].map(|side| side as f32 * 0.5);
    let width = picture.width.max(1) as usize;
    let pixels = picture.rgba.as_chunks::<4>().0.iter().enumerate();
    let rgba: Vec<u8> = pixels
        .flat_map(|(index, [r, g, b, a])| {
            // From where the bow of the nearest corner has its middle.
            let past = |at: usize, half: f32| (at as f32 + 0.5 - half).abs() - half + radius;
            let (across, down) = (past(index % width, wide), past(index / width, high));
            // How far inside of the edge the middle of the pixel is.
            let inside = radius - across.max(0.0).hypot(down.max(0.0)) - across.max(down).min(0.0);
            let line = 0.22 * (picture.scale + 0.5 - inside).clamp(0.0, 1.0);
            let [r, g, b] = [r, g, b].map(|v| (f32::from(*v) * (1.0 - line) + 128.0 * line) as u8);
            let cover = (inside + 0.5).clamp(0.0, 1.0);
            [r, g, b, (f32::from(*a) * cover) as u8]
        })
        .collect();
    FramePixels {
        rgba: rgba.into(),
        ..picture.clone()
    }
}

/// The head of the README.
fn draw_hero(dark: bool) -> Result<FramePixels> {
    let app = App::new(AppSpec::new("hero", hero::SIZE, Hero::default, hero::view))
        .compositor(GlassCompositor::new(|hero: &Hero| &hero.glass));
    let mut stepper = app.headless_stepper(config(dark))?;
    let dunes = dunes::picture(dark, [2400, 1040]);
    stepper.update(|hero, _| {
        hero.dunes = Some(dunes);
        hero.dark = dark;
    });
    for _ in 0..3 {
        stepper.step_frame()?;
    }
    stepper.runtime_mut().state.glass.settle();
    // The wave of the slider rises from a straight line.
    for _ in 0..90 {
        stepper.step_frame()?;
    }
    Ok(round(&read(&mut stepper)?))
}

/// Every frame of the film, at a scale at which it is still quick to load.
fn draw_film(dark: bool, folder: &Path) -> Result<()> {
    let app = App::new(AppSpec::new("film", film::SIZE, Film::default, film::view))
        .compositor(GlassCompositor::new(|film: &Film| &film.glass));
    let mut stepper = app.headless_stepper(config(dark).scale(FILM_SCALE))?;
    let dunes = dunes::picture(dark, [1356, 504]);
    stepper.update(|film, _| {
        film.dunes = Some(dunes);
        film.dark = dark;
    });
    for _ in 0..3 {
        stepper.step_frame()?;
    }
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    for frame in 0..film::FRAMES {
        film::happen(&mut stepper, frame)?;
        stepper.step_frame()?;
        let mut picture = read(&mut stepper)?;
        picture.scale = FILM_SCALE;
        write(&round(&picture), &folder.join(format!("{frame:03}.png")))?;
    }
    Ok(())
}

fn write(picture: &FramePixels, path: &Path) -> Result<()> {
    let png = picture.to_png().ok_or("no pixels")?;
    fs::write(path, png).map_err(|error| error.to_string())
}

/// Rounds the corners of the windows that the other examples drew into this directory.
fn frame_shots(folder: &Path) -> Result<()> {
    let say = |error: io::Error| error.to_string();
    for entry in fs::read_dir(folder).map_err(say)? {
        let path = entry.map_err(say)?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        let Some(name) = name.and_then(|name| name.strip_prefix("shot-")) else {
            continue;
        };
        let png = fs::read(&path).map_err(say)?;
        let shot = rune::image::png_rgba8(&png).map_err(|error| error.to_string())?;
        let picture = FramePixels {
            width: shot.width(),
            height: shot.height(),
            scale: SCALE,
            rgba: shot.into_raw().into(),
        };
        write(&round(&picture), &folder.join(name))?;
        fs::remove_file(&path).map_err(say)?;
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let Some(folder) = arguments.next() else {
        return Err(io::Error::other("name a directory for the pictures"));
    };
    let only = arguments.next();
    let folder = Path::new(&folder);
    fs::create_dir_all(folder)?;
    let wanted = |name: &str| only.as_ref().is_none_or(|only| only == name);
    draw_all(folder, wanted).map_err(io::Error::other)
}

fn draw_all(folder: &Path, wanted: impl Fn(&str) -> bool) -> Result<()> {
    const THEMES: [(&str, bool); 2] = [("light", false), ("dark", true)];
    frame_shots(folder)?;
    for (theme, dark) in THEMES {
        if wanted("hero") {
            write(&draw_hero(dark)?, &folder.join(format!("hero-{theme}.png")))?;
        }
    }
    if wanted("film") {
        // It takes minutes, and half as many like this.
        std::thread::scope(|scope| {
            let film = |theme: &str, dark| draw_film(dark, &folder.join(format!("film-{theme}")));
            let films = THEMES.map(|(theme, dark)| scope.spawn(move || film(theme, dark)));
            films.into_iter().try_for_each(|film| {
                let done = film.join();
                done.map_err(|_| "a film broke off".to_owned())?
            })
        })?;
    }
    let mut wanted = FIGURES
        .iter()
        .filter(|figure| wanted(figure.name))
        .peekable();
    if wanted.peek().is_none() {
        return Ok(());
    }
    let pictures = Pictures {
        covers: covers::all(),
        leaves: leaves::picture(),
        dunes: [false, true].map(|night| dunes::picture(night, [1440, 624])),
    };
    for figure in wanted {
        for (theme, dark) in THEMES {
            let name = format!("{}-{theme}.png", figure.name);
            write(&draw(figure, &pictures, dark)?, &folder.join(name))?;
        }
    }
    Ok(())
}
