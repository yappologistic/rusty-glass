//! What each component looks like and does in the states that `components.rs` does not go through.

use rune::{El, Key};
use rusty_glass::components::{
    Button, Fab, IconButton, Menu, MenuItem, Segments, Slider, Switch, Toolbar,
};
use rusty_glass::material3::Role;

use crate::components::{SIGN, click, click_at, focused, key, log, note, page, rect, rig, scheme};
use crate::rig::{Rig, State, contrast};

/// How much more blue than green there is: the scheme of these tests is violet.
fn violet([_, g, b]: [u8; 3]) -> i32 {
    i32::from(b) - i32::from(g)
}

#[test]
fn a_button_that_cannot_be_used_has_no_colour() {
    let view = |state: &State| {
        let scheme = scheme(state);
        let mut group = state.glass.group("buttons");
        let button = |name: &str| {
            IconButton::new(&scheme, name, &SIGN, name)
                .color(Role::Primary)
                .disabled(state.out)
                .on_press(note("pressed"))
        };
        let own = button("own").el(&mut group);
        let bar = Toolbar::new(&scheme, "bar", "Bar")
            .item(button("filled"))
            .item(button("switched").color(Role::Surface).checked(true))
            .item(button("bare").color(Role::Surface))
            .el(&mut group);
        page(group.el(rune::row().gap(24.0).child(own).child(bar)))
    };
    for round in [0, 1] {
        let picture = |out: bool| {
            let mut rig = rig(view, |state| {
                state.out = out;
                state.round = round;
            })?;
            let picture = rig.picture();
            Some(["own", "filled", "switched", "bare"].map(|name| {
                let [x, y, _, h] = rect(&rig, "button", name);
                picture.at(x + 9.0, y + h * 0.5)
            }))
        };
        let (Some(usable), Some(greyed)) = (picture(false), picture(true)) else {
            return;
        };
        for colour in &usable[..2] {
            assert!(violet(*colour) > 24, "{colour:?}");
        }
        for (index, colour) in greyed.into_iter().enumerate() {
            assert!(violet(colour) < 18, "{index}: {colour:?}, {round}");
        }
        // On a bar the grey fill stays, and what had none gets none.
        let [_, filled, switched, bare] = greyed;
        assert_eq!(filled, switched);
        assert_ne!(filled, bare);
    }
}

#[test]
fn long_words_stay_on_their_glass() {
    const LONG: &str = "Benachrichtigungseinstellungen";
    let view = |state: &State| {
        let scheme = scheme(state);
        let mut group = state.glass.group("long");
        let tight = |el: El| rune::row().w(120.0).child(el);
        let own = Button::new(&scheme, "own", LONG).icon(&SIGN).el(&mut group);
        let fab = Fab::new(&scheme, "fab", &SIGN, LONG)
            .extended()
            .el(&mut group);
        let bar = Toolbar::new(&scheme, "bar", "Bar")
            .child(|ground| tight(Button::new(&scheme, "on", LONG).on(ground)))
            .el(&mut group);
        let spans = Segments::new(&scheme, "span", "Span", 0)
            .item(LONG)
            .icon_item(&SIGN, LONG)
            .on_choose(&mut group, |_: &mut State, _, _| {});
        let all = rune::col()
            .gap(16.0)
            .items_start()
            .child(tight(own))
            .child(tight(fab))
            .child(bar)
            .child(spans);
        page(group.el(all))
    };
    let Some(rig) = rig(view, |_| {}) else {
        return;
    };
    let all = rig.stepper.runtime().elements();
    let words: Vec<_> = all
        .iter()
        .filter(|el| el.text.as_deref() == Some(LONG))
        .collect();
    // A choice is there twice: in the ink of the glass, and in that of the marker.
    assert_eq!(words.len(), 7);
    for el in words {
        let [_, _, width, _] = el.rect;
        assert!((20.0..=96.0).contains(&width), "{}: {width}", el.path);
    }
    for role in ["button", "radio"] {
        for el in all.iter().filter(|el| el.role == role) {
            let [x, _, width, _] = el.rect;
            assert!(width <= 120.1 && x >= 199.9, "{}: {:?}", el.path, el.rect);
        }
    }
}

fn stepped(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("stepped");
    let slider = Slider::new("level", "Level", 0.5)
        .step(0.25)
        .width(200.0)
        .on_change(|_: &mut State, _, _| {});
    let on = Switch::new("on", "On", true).on_press(note("on"));
    let off = Switch::new("off", "Off", false).on_press(note("off"));
    let bar = Toolbar::new(&scheme, "bar", "Bar")
        .child(|ground| rune::row().px(8.0).child(slider.on(ground)))
        .child(|ground| on.on(ground))
        .child(|ground| off.on(ground))
        .el(&mut group);
    page(group.el(rune::row().child(bar)))
}

#[test]
fn a_slider_shows_its_steps_and_who_holds_it() {
    let Some(mut rig) = Rig::new((800.0, 400.0), 2.0, |state| state.view = stepped) else {
        return;
    };
    rig.settle();
    let [x, y, _, h] = rect(&rig, "slider", "Level");
    let line = y + h * 0.5;
    let picture = rig.picture();
    // Between the middles of the round ends, at 8 and 192, in quarters. The handle is on one.
    for tick in [8.0, 54.0, 146.0, 192.0] {
        let seen = contrast(
            picture.colour(x + tick, line),
            picture.colour(x + tick, line - 5.0),
        );
        assert!(seen > 3.0, "{tick}: {seen}");
    }
    let track = picture.colour(x + 30.0, line);
    assert_eq!(track, picture.colour(x + 70.0, line));
    // The handle is 4 wide, and 2 while the keyboard has it, with a ring around it.
    let dark = |picture: &crate::rig::Picture, at: f32| {
        contrast(
            picture.colour(x + 100.0 + at, y + 12.0),
            picture.colour(x + 30.0, y + 12.0),
        ) > 3.0
    };
    assert!(dark(&picture, 0.0) && dark(&picture, 1.6) && !dark(&picture, 4.9));
    key(&mut rig, Key::Tab);
    assert_eq!(focused(&rig).as_deref(), Some("Level"));
    rig.frames(30);
    let picture = rig.picture();
    assert!(dark(&picture, 0.0) && !dark(&picture, 1.6) && dark(&picture, 4.9));
}

#[test]
fn the_handle_of_a_switch_answers_the_pointer() {
    let Some(mut rig) = rig(stepped, |_| {}) else {
        return;
    };
    let before = rig.picture();
    for (name, handle, track) in [("On", 36.0, 12.0), ("Off", 16.0, 38.0)] {
        let [x, y, w, h] = rect(&rig, "switch", name);
        let at = |along: f32| (x + along, y + h * 0.5);
        rig.stepper
            .runtime_mut()
            .pointer_move(x + w * 0.5, y + h * 0.5);
        rig.frames(30);
        let picture = rig.picture();
        let (handle, track) = (at(handle), at(track));
        assert_ne!(
            picture.at(handle.0, handle.1),
            before.at(handle.0, handle.1),
            "{name}"
        );
        let seen = contrast(
            picture.colour(handle.0, handle.1),
            picture.colour(track.0, track.1),
        );
        assert!(seen >= 3.0, "{name}: {seen}");
        rig.stepper.runtime_mut().pointer_move(700.0, 700.0);
        rig.frames(30);
        assert!(rig.picture() == before, "{name} does not go back");
    }
}

const CHAPTERS: [&str; 9] = [
    "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine",
];

/// A menu of nine lines in the room of five. It opens upward on an odd `page`.
fn chapters(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("chapters");
    let button = IconButton::new(&scheme, "button", &SIGN, "Chapters")
        .on_press(|state: &mut State| state.out = true);
    let mut menu = Menu::new(&scheme, "menu", button, state.out)
        .max_height(248.0)
        .on_choose(|state: &mut State, index, _| state.log.push(index.to_string()))
        .on_dismiss(|state: &mut State| state.out = false);
    if state.page == 1 {
        menu = menu.above();
    }
    for (index, name) in CHAPTERS.into_iter().enumerate() {
        menu = menu.item(MenuItem::new(name).checked(index == 7));
    }
    let menu = menu.el(&mut group);
    page(group.el(rune::row().child(menu)))
}

/// Where the glass of the menu is.
fn panel(rig: &Rig) -> [f32; 4] {
    let mut all = rig.stepper.runtime().elements().into_iter();
    all.find(|el| el.path.ends_with("/menu")).unwrap().rect
}

/// The lines of the open menu that can be seen in full.
fn in_sight(rig: &Rig) -> Vec<String> {
    let panel = panel(rig);
    let all = rig.stepper.runtime().elements().into_iter();
    all.filter(|el| el.role == "menuitemradio")
        .filter(|el| {
            let [_, y, _, h] = el.rect;
            y >= panel[1] - 0.1 && y + h <= panel[1] + panel[3] + 0.1
        })
        .filter_map(|el| el.accessible_name)
        .collect()
}

#[test]
fn a_long_menu_scrolls_to_what_the_keys_reach() {
    let Some(mut rig) = rig(chapters, |_| {}) else {
        return;
    };
    key(&mut rig, Key::Tab);
    key(&mut rig, Key::Enter);
    rig.settle();
    let panel = panel(&rig);
    assert!((panel[3] - 248.0).abs() < 0.1, "{panel:?}");
    // It opens at the line that is in force.
    for (pressed, wanted) in [
        (None, "Eight"),
        (Some(Key::Home), "One"),
        (Some(Key::End), "Nine"),
        (Some(Key::Down), "One"),
        (Some(Key::Up), "Nine"),
        (Some(Key::Text("t".to_owned())), "Two"),
        (Some(Key::Text("h".to_owned())), "Three"),
    ] {
        if let Some(pressed) = pressed {
            key(&mut rig, pressed);
        }
        assert_eq!(focused(&rig).as_deref(), Some(wanted));
        rig.frames(40);
        let seen = in_sight(&rig);
        assert!(seen.iter().any(|name| name == wanted), "{wanted}: {seen:?}");
        assert!(seen.len() <= 5, "{seen:?}");
    }
    key(&mut rig, Key::Enter);
    assert_eq!(log(&mut rig), ["2"]);
    // The part below the edge is not there for the pointer.
    click_at(&mut rig, panel[0] + 20.0, panel[1] + panel[3] + 30.0);
    rig.settle();
    assert_eq!(log(&mut rig), [""; 0]);
    assert!(!rig.stepper.runtime_mut().state.out);
}

#[test]
fn a_menu_can_open_upward() {
    let Some(mut rig) = rig(chapters, |state| state.page = 1) else {
        return;
    };
    let button = rect(&rig, "button", "Chapters");
    click(&mut rig, "button", "Chapters");
    rig.settle();
    let [_, y, _, h] = panel(&rig);
    // The button has a target of 48 around its 40.
    assert!(
        (button[1] - 4.0 - (y + h) - 8.0).abs() < 0.1,
        "{y} {h} {button:?}"
    );
    key(&mut rig, Key::Escape);
    rig.settle();
    assert_eq!(rect(&rig, "button", "Chapters"), button);
}

/// Not by its colour alone: in the place of the icon there is a check, and nothing in the others.
#[test]
fn the_line_in_force_has_a_check() {
    let Some(mut rig) = rig(chapters, |state| state.out = true) else {
        return;
    };
    rig.frames(40);
    let picture = rig.picture();
    let marks = |name: &str| {
        let [x, y, _, h] = rect(&rig, "menuitemradio", name);
        let ground = picture.colour(x + 6.0, y + h * 0.5);
        (0..20_u8)
            .flat_map(|across| (0..20_u8).map(move |down| (across, down)))
            .filter(|(across, down)| {
                let at = picture.colour(
                    x + 12.0 + f32::from(*across),
                    y + h * 0.5 - 10.0 + f32::from(*down),
                );
                contrast(at, ground) > 3.0
            })
            .count()
    };
    let seen = in_sight(&rig);
    assert!(seen.iter().any(|name| name == "Eight"), "{seen:?}");
    assert!(marks("Eight") > 15, "{}", marks("Eight"));
    let other = seen.iter().find(|name| *name != "Eight").unwrap();
    assert_eq!(marks(other), 0);
}
