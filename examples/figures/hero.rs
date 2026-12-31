//! The picture at the head of the README: a player over dunes, all of it of the crate's components.

use rune::{Color, Cx, El, Pixels, SurfaceFit, col, el, icon, row};
use rusty_glass::components::{
    Fab, Ground, IconButton, Menu, MenuItem, Segments, Size, Slider, Switch, Toolbar, Width,
};
use rusty_glass::material3::{Role, Scheme, Seed, type_scale};
use rusty_glass::{Env, Stage};

use crate::icons;

/// Points of the window.
pub(crate) const SIZE: (f32, f32) = (1200.0, 520.0);

#[derive(Default)]
pub(crate) struct Hero {
    pub(crate) glass: Stage,
    pub(crate) dunes: Option<Pixels>,
    pub(crate) dark: bool,
}

/// Nobody presses anything in a picture.
fn nothing(_: &mut Hero) {}

pub(crate) fn view(hero: &Hero, cx: &mut Cx<Hero>) -> El {
    let seed = Seed::new(Color::srgb(crate::RUST));
    let scheme = seed.scheme(hero.dark);
    hero.glass.set_env(Env::of(cx, scheme.on_surface));
    let ground = el().absolute(0.0, 0.0).w_full().h_full();
    let ground = match &hero.dunes {
        Some(dunes) => ground.pixels_fit(dunes, SurfaceFit::Fill),
        None => ground,
    };
    let middle = |top: Option<f32>, bottom: Option<f32>| {
        row()
            .pin(Some(0.0), top, Some(0.0), bottom)
            .justify_center()
    };
    el().w_full()
        .h_full()
        .child(ground)
        .child(middle(Some(40.0), None).child(spans(hero, &scheme)))
        .child(
            row()
                .pin(Some(56.0), Some(0.0), None, Some(0.0))
                .items_center()
                .child(card(hero, &scheme)),
        )
        .child(
            middle(Some(0.0), Some(0.0))
                .items_center()
                .child(transport(hero, &scheme)),
        )
        .child(
            row()
                .pin(None, Some(40.0), Some(56.0), None)
                .child(menu(hero, &scheme)),
        )
        .child(middle(None, Some(40.0)).child(player(hero, &scheme)))
}

fn spans(hero: &Hero, scheme: &Scheme) -> El {
    let mut group = hero.glass.group("spans");
    let spans = Segments::new(scheme, "span", "Sort by", 0)
        .item("New")
        .item("Played")
        .item("Liked")
        .on_choose(&mut group, |_: &mut Hero, _, _| {});
    group.el(row().child(spans))
}

/// Glass of one's own, with Material's controls on it.
fn card(hero: &Hero, scheme: &Scheme) -> El {
    let mut group = hero.glass.group("card");
    let piece = group
        .piece("card", scheme.glass())
        .size(280.0, 216.0)
        .radius(32.0);
    let ground = Ground::of(scheme, &piece);
    let line = |name: &'static str, control: El| {
        let words = rune::text(name)
            .font(type_scale::BODY_LARGE)
            .live_text_color(ground.ink());
        row()
            .w_full()
            .h(52.0)
            .items_center()
            .justify_between()
            .child(words)
            .child(control)
    };
    let warm = Switch::new("warm", "Warm colours", true).on_press(nothing);
    let calm = Switch::new("calm", "Less motion", false).on_press(nothing);
    let amount = Slider::new("amount", "Glass", 0.5)
        .width(148.0)
        .on_change(|_: &mut Hero, _, _| {});
    let title = rune::text("Appearance")
        .font(type_scale::TITLE_LARGE_EMPHASIZED)
        .live_text_color(ground.ink());
    let lines = col()
        .w_full()
        .px(24.0)
        .py(12.0)
        .child(row().h(36.0).items_center().child(title))
        .child(line("Warm colours", warm.on(&ground)))
        .child(line("Less motion", calm.on(&ground)))
        .child(line("Glass", amount.on(&ground)));
    let card = piece.child(lines).el();
    group.el(row().child(card))
}

fn transport(hero: &Hero, scheme: &Scheme) -> El {
    let mut group = hero.glass.group("transport");
    let side = |key, sign, label| {
        IconButton::new(scheme, key, sign, label)
            .size(Size::Large)
            .width(Width::Narrow)
            .on_press(nothing)
    };
    let back = side("back", &icons::BACK, "Previous").el(&mut group);
    let play = IconButton::new(scheme, "play", &icons::PAUSE, "Pause")
        .size(Size::Large)
        .width(Width::Wide)
        .color(Role::Primary)
        .square()
        .on_press(nothing)
        .el(&mut group);
    let next = side("next", &icons::NEXT, "Next").el(&mut group);
    group.el(row().gap(8.0).child(back).child(play).child(next))
}

fn menu(hero: &Hero, scheme: &Scheme) -> El {
    let mut group = hero.glass.group("more");
    let button = IconButton::new(scheme, "more", &icons::MORE, "More")
        .size(Size::Medium)
        .on_press(nothing);
    let menu = Menu::new(scheme, "lines", button, true)
        .item(MenuItem::new("Add to queue").icon(&icons::LIST))
        .item(MenuItem::new("Add to playlist").icon(&icons::PLUS))
        .item(MenuItem::new("Go to album").icon(&icons::DISC))
        .item(MenuItem::new("Colours").icon(&icons::PALETTE).apart())
        .on_choose(|_: &mut Hero, _, _| {})
        .on_dismiss(nothing)
        .el(&mut group);
    group.el(row().child(menu))
}

/// The place in the song, and the action that parts from its bar.
fn player(hero: &Hero, scheme: &Scheme) -> El {
    let mut group = hero.glass.group("player");
    let like = IconButton::new(scheme, "like", &icons::HEART_LINE, "Like")
        .icon_checked(&icons::HEART)
        .checked(true)
        .on_press(nothing);
    let queue = IconButton::new(scheme, "queue", &icons::LIST, "Queue").on_press(nothing);
    let place = Slider::new("place", "Place in the song", 0.62)
        .width(260.0)
        .wavy(true)
        .on_change(|_: &mut Hero, _, _| {});
    let add = Fab::new(scheme, "add", &icons::LIST_ADD, "Add to the queue").on_press(nothing);
    let bar = Toolbar::new(scheme, "bar", "Song")
        .item(like)
        .child(|ground| row().px(8.0).child(place.on(ground)))
        .child(|ground| {
            let sign = icon(&icons::SOUND, 24.0).live_text_color(ground.ink());
            row().px(12.0).child(sign)
        })
        .item(queue)
        .action(add, true)
        .el(&mut group);
    group.el(row().child(bar))
}
