//! The moving picture of the README: one press after the other, over the same dunes.

use rune::tooling::HeadlessStepper;
use rune::{Color, Cx, El, Pixels, SurfaceFit, el, row};
use rusty_glass::components::{FabMenu, IconButton, Menu, MenuItem, Size, Width};
use rusty_glass::material3::{Role, Scheme, Seed};
use rusty_glass::{Env, Stage};

use crate::{Result, icons};

/// Points of the picture.
pub(crate) const SIZE: (f32, f32) = (904.0, 336.0);
/// Frames of a sixtieth of a second. The last is followed by the first.
pub(crate) const FRAMES: u32 = 312;
/// Which button is pressed when, for a tenth of a second.
const PRESSES: [(u32, &str); 6] = [
    (18, "play"),
    (66, "more"),
    (138, "more"),
    (168, "create"),
    (228, "create"),
    (258, "play"),
];

#[expect(
    clippy::struct_excessive_bools,
    reason = "one for each button, and the theme"
)]
#[derive(Default)]
pub(crate) struct Film {
    pub(crate) glass: Stage,
    pub(crate) dunes: Option<Pixels>,
    pub(crate) dark: bool,
    playing: bool,
    more: bool,
    create: bool,
}

/// What a person does before this frame.
pub(crate) fn happen(stepper: &mut HeadlessStepper<Film>, frame: u32) -> Result<()> {
    for (at, key) in PRESSES {
        let (down, up) = (frame == at, frame == at + 6);
        if !down && !up {
            continue;
        }
        let place = stepper.runtime_mut().find(key);
        let (x, y) = place.ok_or_else(|| format!("no button {key}"))?;
        if down {
            stepper.runtime_mut().pointer_move(x, y);
            stepper.runtime_mut().pointer_down(x, y);
        } else {
            stepper.runtime_mut().pointer_up(x, y);
        }
    }
    Ok(())
}

pub(crate) fn view(film: &Film, cx: &mut Cx<Film>) -> El {
    let scheme = Seed::new(Color::srgb(crate::RUST)).scheme(film.dark);
    film.glass.set_env(Env::of(cx, scheme.on_surface));
    let ground = el().absolute(0.0, 0.0).w_full().h_full();
    let ground = match &film.dunes {
        Some(dunes) => ground.pixels_fit(dunes, SurfaceFit::Fill),
        None => ground,
    };
    let middle = row()
        .absolute(48.0, 0.0)
        .size(304.0, SIZE.1)
        .center()
        .child(transport(film, &scheme));
    el().w_full()
        .h_full()
        .child(ground)
        .child(middle)
        .child(row().absolute(420.0, 28.0).child(menu(film, &scheme)))
        .child(
            row()
                .pin(None, None, Some(56.0), Some(28.0))
                .child(create(film, &scheme)),
        )
}

fn transport(film: &Film, scheme: &Scheme) -> El {
    let mut group = film.glass.group("transport");
    let side = |key, sign, label| {
        IconButton::new(scheme, key, sign, label)
            .size(Size::Large)
            .width(Width::Narrow)
            .behind("play")
            .shown(film.playing)
            .on_press(|_: &mut Film| {})
    };
    let (sign, label) = if film.playing {
        (&icons::PAUSE, "Pause")
    } else {
        (&icons::PLAY, "Play")
    };
    let mut play = IconButton::new(scheme, "play", sign, label)
        .size(Size::Large)
        .width(Width::Wide)
        .color(Role::Primary)
        .on_press(|film: &mut Film| film.playing = !film.playing);
    if film.playing {
        play = play.square();
    }
    let back = side("back", &icons::BACK, "Previous").el(&mut group);
    let play = play.el(&mut group);
    let next = side("next", &icons::NEXT, "Next").el(&mut group);
    group.el(row().gap(8.0).child(back).child(play).child(next))
}

fn menu(film: &Film, scheme: &Scheme) -> El {
    let mut group = film.glass.group("more");
    let button = IconButton::new(scheme, "more", &icons::MORE, "More")
        .size(Size::Medium)
        .on_press(|film: &mut Film| film.more = !film.more);
    let menu = Menu::new(scheme, "lines", button, film.more)
        .at_start()
        .item(MenuItem::new("Add to queue").icon(&icons::LIST))
        .item(MenuItem::new("Add to playlist").icon(&icons::PLUS))
        .item(MenuItem::new("Go to album").icon(&icons::DISC))
        .on_choose(|_: &mut Film, _, _| {})
        .on_dismiss(|film: &mut Film| film.more = false)
        .el(&mut group);
    group.el(row().child(menu))
}

fn create(film: &Film, scheme: &Scheme) -> El {
    let mut group = film.glass.group("create");
    let menu = FabMenu::new(scheme, "create", &icons::PLUS, "Create", film.create)
        .item(&icons::LIST, "Playlist")
        .item(&icons::PHOTO, "Cover")
        .item(&icons::EDIT, "Note")
        .on_toggle(|film: &mut Film| film.create = !film.create)
        .on_choose(|_: &mut Film, _, _| {})
        .el(&mut group);
    group.el(row().child(menu))
}
