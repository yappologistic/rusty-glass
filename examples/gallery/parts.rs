//! What floats over the wall. Every function is one group of glass, made of the crate's components.

use rune::{Color, El, Tx};
use rusty_glass::Glass;
use rusty_glass::components::{
    Fab, FabMenu, Ground, IconButton, Menu, MenuItem, NavigationBar, NavigationRail, Segments,
    Size, Slider, Snackbar, Switch, Toolbar, Width,
};
use rusty_glass::material3::{Role, Scheme, type_scale};

use crate::{SEEDS, State, icons};

const PLACES: [(&rune::Icon, &rune::Icon, &str); 4] = [
    (&icons::HOME_LINE, &icons::HOME, "Home"),
    (&icons::SEARCH, &icons::SEARCH, "Search"),
    (&icons::DISC_LINE, &icons::DISC, "Albums"),
    (&icons::PERSON_LINE, &icons::PERSON, "You"),
];

/// Where one is, at the side of a wide window.
pub(crate) fn rail(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("rail");
    let mut rail = NavigationRail::new(scheme, "places", "Places", state.place);
    for (line, filled, name) in PLACES {
        rail = rail.item(line, filled, name);
    }
    let rail = rail.on_choose(&mut group, |state: &mut State, place, _| {
        state.place = place;
    });
    group.el(rune::row().child(rail))
}

/// The same at the foot of a narrow one, with the message that comes out of it.
pub(crate) fn bar(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("bar");
    let mut bar = NavigationBar::new(scheme, "places", "Places", state.place);
    for (line, filled, name) in PLACES {
        bar = bar.item(line, filled, name);
    }
    let bar = bar.on_choose(&mut group, |state: &mut State, place, _| {
        state.place = place;
    });
    let message = message(state, scheme)
        .width(328.0)
        .behind("places")
        .el(&mut group);
    group.el(rune::col()
        .items_center()
        .gap(8.0)
        .child(message)
        .child(bar))
}

pub(crate) fn spans(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("spans");
    let spans = Segments::new(scheme, "span", "Sort by", state.span)
        .item("New")
        .item("Played")
        .item("Liked")
        .on_choose(&mut group, |state: &mut State, span, _| state.span = span);
    group.el(rune::row().child(spans))
}

pub(crate) fn more(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("more");
    let button = IconButton::new(scheme, "more", &icons::MORE, "More")
        .size(Size::Medium)
        .on_press(|state: &mut State| state.more = true);
    let menu = Menu::new(scheme, "more menu", button, state.more)
        .item(MenuItem::new("Add to queue").icon(&icons::LIST).hint("Q"))
        .item(MenuItem::new("Add to playlist").icon(&icons::PLUS))
        .item(
            MenuItem::new("Go to album")
                .icon(&icons::DISC)
                .disabled(true),
        )
        .item(MenuItem::new("Rate").icon(&icons::STAR).hint("R").apart())
        .on_choose(|state: &mut State, _, _| {
            state.more = false;
            state.told = true;
        })
        .on_dismiss(|state: &mut State| state.more = false)
        .el(&mut group);
    group.el(rune::row().child(menu))
}

/// Previous and next come out from behind play.
pub(crate) fn transport(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("transport");
    let side = |key, icon, label| {
        IconButton::new(scheme, key, icon, label)
            .size(Size::Large)
            .width(Width::Narrow)
            .behind("play")
            .shown(state.playing)
            .on_press(|_: &mut State| {})
    };
    let (icon, label) = if state.playing {
        (&icons::PAUSE, "Pause")
    } else {
        (&icons::PLAY, "Play")
    };
    let mut play = IconButton::new(scheme, "play", icon, label)
        .size(Size::Large)
        .width(Width::Wide)
        .color(Role::Primary)
        .on_press(|state: &mut State| state.playing = !state.playing);
    if state.playing {
        play = play.square();
    }
    let back = side("back", &icons::BACK, "Previous").el(&mut group);
    let play = play.el(&mut group);
    let next = side("next", &icons::NEXT, "Next").el(&mut group);
    group.el(rune::row().gap(8.0).child(back).child(play).child(next))
}

/// Clear glass is for a bold symbol over a picture.
pub(crate) fn expand(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("expand");
    let button = IconButton::new(scheme, "expand", &icons::EXPAND, "Full screen")
        .size(Size::Medium)
        .glass(Glass::clear())
        .on_press(|_: &mut State| {})
        .el(&mut group);
    group.el(rune::row().child(button))
}

/// Tools for what is chosen, the action that parts from them, and the message out of them.
pub(crate) fn tools(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("tools");
    let like = IconButton::new(scheme, "like", &icons::HEART_LINE, "Like")
        .icon_checked(&icons::HEART)
        .checked(state.liked)
        .on_press(|state: &mut State| state.liked = !state.liked);
    let rate = IconButton::new(scheme, "rate", &icons::STAR_LINE, "Rate")
        .icon_checked(&icons::STAR)
        .checked(state.rated)
        .on_press(|state: &mut State| state.rated = !state.rated);
    let queue =
        IconButton::new(scheme, "queue", &icons::LIST, "Queue").on_press(|_: &mut State| {});
    let album = IconButton::new(scheme, "album", &icons::DISC, "Album")
        .disabled(true)
        .on_press(|_: &mut State| {});
    let volume = Slider::new("volume", "Volume", state.volume)
        .width(168.0)
        .on_change(|state: &mut State, volume, _| state.volume = volume);
    let add = Fab::new(scheme, "add", &icons::PLUS, "Add").on_press(|state: &mut State| {
        state.told = !state.told;
    });
    let bar = Toolbar::new(scheme, "tools", "Song")
        .item(like)
        .item(rate)
        .item(queue)
        .item(album)
        .child(|ground| {
            rune::row()
                .items_center()
                .gap(12.0)
                .px(8.0)
                .child(rune::icon(&icons::SOUND, 24.0).live_text_color(ground.ink()))
                .child(volume.on(ground))
        })
        .action(add, state.liked)
        .el(&mut group);
    let message = message(state, scheme).behind("tools").el(&mut group);
    group.el(rune::col().gap(8.0).child(message).child(bar))
}

fn message<'a>(state: &State, scheme: &'a Scheme) -> Snackbar<'a> {
    Snackbar::new(scheme, "message", "Added to the queue", state.told)
        .action("Undo", |state: &mut State| state.told = false)
        .dismiss("Dismiss", |state: &mut State| state.told = false)
}

pub(crate) fn create(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("create");
    let menu = FabMenu::new(scheme, "create", &icons::PLUS, "Create", state.create)
        .item(&icons::LIST, "Playlist")
        .item(&icons::PHOTO, "Cover")
        .item(&icons::EDIT, "Note")
        .on_toggle(|state: &mut State| state.create = !state.create)
        .on_choose(|state: &mut State, _, _| state.create = false)
        .el(&mut group);
    group.el(rune::row().child(menu))
}

/// The switches of the gallery itself, on glass of its own with Material's controls on it.
pub(crate) fn appearance(state: &State, scheme: &Scheme) -> El {
    let mut group = state.glass.group("appearance");
    let glass = scheme.glass();
    let piece = group
        .piece("appearance", glass)
        .size(320.0, 280.0)
        .radius(32.0);
    let ground = Ground::new(scheme, &state.glass, glass, &piece.ink());
    let words = |words: &'static str| {
        rune::text(words)
            .font(type_scale::BODY_LARGE)
            .live_text_color(ground.ink())
    };
    let line = |name: &'static str, control: El| {
        rune::row()
            .w_full()
            .items_center()
            .justify_between()
            .child(words(name))
            .child(control)
    };
    let dark = Switch::new("dark", "Dark theme", state.dark)
        .on_press(|state: &mut State| state.dark = !state.dark);
    let still = Switch::new("still", "Less motion", state.still)
        .on_press(|state: &mut State| state.still = !state.still);
    let amount = Slider::new("strength", "How much glass", state.strength)
        .width(148.0)
        .on_change(|state: &mut State, strength, _| state.strength = strength);
    let seeds = SEEDS.iter().enumerate().map(|(index, seed)| {
        let chosen = state.seed == index;
        rune::row()
            .key(format!("seed {index}"))
            .size(48.0, 48.0)
            .center()
            .role("radio")
            .label(seed.1)
            .checked(chosen)
            .focus_selected(chosen)
            .focusable(true)
            .radius(24.0)
            .focus_ring(2.0, -2.0, ground.line())
            .on_press(move |state: &mut State, _: &mut Tx| state.seed = index)
            .child(
                rune::row()
                    .size(32.0, 32.0)
                    .center()
                    .radius(16.0)
                    .fill(Color::srgb(seed.0))
                    .border(2.0, ground.line())
                    .children(
                        chosen.then(|| rune::el().size(12.0, 12.0).radius(6.0).fill(Color::WHITE)),
                    ),
            )
    });
    let seeds = rune::row()
        .w_full()
        .justify_between()
        .role("radiogroup")
        .label("Seed")
        .focus_group()
        .children(seeds);
    let content = rune::col()
        .w_full()
        .px(24.0)
        .py(16.0)
        .child(
            rune::row().h(40.0).items_center().child(
                rune::text("Appearance")
                    .font(type_scale::TITLE_LARGE_EMPHASIZED)
                    .live_text_color(ground.ink()),
            ),
        )
        .child(line("Dark theme", dark.on(&ground)))
        .child(line("Less motion", still.on(&ground)))
        .child(line("Glass", amount.on(&ground)))
        .child(seeds);
    let piece = piece.child(content).el();
    group.el(rune::row().child(piece))
}
