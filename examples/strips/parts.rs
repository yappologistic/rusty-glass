//! The components that move, each in a group of its own.

use rune::{Color, El};
use rusty_glass::components::{Fab, FabMenu, IconButton, Menu, MenuItem, Snackbar, Toolbar};
use rusty_glass::material3::Seed;

use crate::{State, icons};

/// A round button with four actions over it.
pub(crate) fn fab(state: &State) -> El {
    let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(state.dark);
    let mut group = state.glass.group("fab");
    let menu = FabMenu::new(&scheme, "main", &icons::PLUS, "Create", state.out)
        .item(&icons::DISC, "Album")
        .item(&icons::LIST, "Playlist")
        .item(&icons::PHOTO, "Cover")
        .item(&icons::EDIT, "Note")
        .on_toggle(|state: &mut State| state.out = !state.out)
        .on_choose(|_: &mut State, _, _| {})
        .el(&mut group);
    group.el(rune::row().child(menu))
}

/// A bar whose action parts from it, and a message that comes out over it.
pub(crate) fn bar(state: &State) -> El {
    let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(state.dark);
    let mut group = state.glass.group("bar");
    let toggle = IconButton::new(&scheme, "main", &icons::HEART, "Like")
        .on_press(|state: &mut State| state.out = !state.out);
    let quiet =
        |key, icon, label| IconButton::new(&scheme, key, icon, label).on_press(|_: &mut State| {});
    let edit = Fab::new(&scheme, "edit", &icons::EDIT, "Edit").on_press(|_: &mut State| {});
    let bar = Toolbar::new(&scheme, "bar", "Tools")
        .item(toggle)
        .item(quiet("list", &icons::LIST, "List"))
        .item(quiet("sound", &icons::SOUND, "Sound"))
        .action(edit, state.out)
        .el(&mut group);
    let message = Snackbar::new(&scheme, "message", "Added to your songs", state.out)
        .width(248.0)
        .behind("bar")
        .action("Undo", |_: &mut State| {})
        .el(&mut group);
    group.el(rune::col()
        .items_center()
        .gap(8.0)
        .child(message)
        .child(bar))
}

/// A menu that opens as one panel.
pub(crate) fn panel(state: &State) -> El {
    let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(state.dark);
    let mut group = state.glass.group("panel");
    let button = IconButton::new(&scheme, "main", &icons::MORE, "More")
        .on_press(|state: &mut State| state.out = !state.out);
    let menu = Menu::new(&scheme, "lines", button, state.out)
        .item(MenuItem::new("Add to queue").icon(&icons::LIST))
        .item(MenuItem::new("Go to album").icon(&icons::DISC))
        .item(MenuItem::new("Appearance").icon(&icons::PALETTE).apart())
        .on_choose(|_: &mut State, _, _| {})
        .on_dismiss(|state: &mut State| state.out = false)
        .el(&mut group);
    group.el(rune::row().child(menu))
}
