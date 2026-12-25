//! The components, driven by pointer and keys and read back as pixels.

use rune::{Color, Direction, El, Icon, Key, KeyEvent, Mods};
use rusty_glass::Env;
use rusty_glass::components::{
    Button, Fab, FabMenu, FabSize, Ground, IconButton, Menu, MenuItem, NavigationBar,
    NavigationRail, Segments, Size, Slider, Snackbar, Switch, TARGET, Toolbar, Width,
};
use rusty_glass::material3::{Role, Scheme, Seed};

use crate::controls::{grouped, search, split};
use crate::rig::{Picture, Rig, State, contrast, grey};

pub(crate) static SIGN: Icon = Icon {
    name: "sign",
    view: 24.0,
    body: r#"<path d="M5 5h14v14H5z"/>"#,
};

/// Theme and page of these windows are read from the state: an odd `round` is dark.
pub(crate) fn scheme(state: &State) -> Scheme {
    Seed::new(Color::srgb(0x0067_50a4)).scheme(state.round % 2 == 1)
}

pub(crate) type View = fn(&State) -> El;

/// A handler that writes down `word`.
pub(crate) fn note(word: &'static str) -> impl Fn(&mut State) + 'static {
    move |state| state.log.push(word.to_owned())
}

pub(crate) fn key(rig: &mut Rig, key: Key) {
    rig.stepper.runtime_mut().key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rig.frames(2);
}

pub(crate) fn log(rig: &mut Rig) -> Vec<String> {
    rig.frames(2);
    std::mem::take(&mut rig.stepper.runtime_mut().state.log)
}

pub(crate) fn focused(rig: &Rig) -> Option<String> {
    let mut all = rig.stepper.runtime().elements().into_iter();
    all.find(|el| el.focused).and_then(|el| el.accessible_name)
}

pub(crate) fn rect(rig: &Rig, role: &str, name: &str) -> [f32; 4] {
    rig.stepper
        .runtime()
        .find_by_role(role, name)
        .unwrap_or_else(|_| panic!("no {role} {name}"))
        .rect
}

pub(crate) fn click_at(rig: &mut Rig, x: f32, y: f32) {
    let runtime = rig.stepper.runtime_mut();
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    rig.frames(1);
    rig.stepper.runtime_mut().pointer_up(x, y);
}

pub(crate) fn click(rig: &mut Rig, role: &str, name: &str) {
    let [x, y, w, h] = rect(rig, role, name);
    click_at(rig, x + w * 0.5, y + h * 0.5);
}

fn tools(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("tools");
    let like = IconButton::new(&scheme, "like", &SIGN, "Like")
        .checked(state.out)
        .on_press(|state: &mut State| state.out = !state.out);
    let next = IconButton::new(&scheme, "next", &SIGN, "Next").on_press(note("next"));
    let gone = IconButton::new(&scheme, "gone", &SIGN, "Gone")
        .disabled(true)
        .on_press(note("gone"));
    let add = Fab::new(&scheme, "add", &SIGN, "Add").on_press(note("add"));
    let bar = Toolbar::new(&scheme, "bar", "Tools")
        .item(like)
        .item(gone)
        .item(next)
        .action(add, state.out)
        .el(&mut group);
    group.el(rune::row().child(bar))
}

fn navigation(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("navigation");
    let bar = NavigationBar::new(&scheme, "pages", "Pages", state.page)
        .item(&SIGN, &SIGN, "Home")
        .item(&SIGN, &SIGN, "Search")
        .item(&SIGN, &SIGN, "You")
        .right_to_left(state.out)
        .on_choose(&mut group, |state: &mut State, page, _| state.page = page);
    group.el(rune::row().child(bar))
}

fn more(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("more");
    let button = IconButton::new(&scheme, "more", &SIGN, "More")
        .size(Size::Medium)
        .on_press(|state: &mut State| state.out = true);
    let menu = Menu::new(&scheme, "menu", button, state.out)
        .item(MenuItem::new("Rename").hint("F2"))
        .item(MenuItem::new("Move").disabled(true))
        .item(MenuItem::new("Delete").apart().icon(&SIGN))
        .on_choose(|state: &mut State, index, _| {
            state.log.push(format!("line {index}"));
            state.out = false;
        })
        .on_dismiss(|state: &mut State| {
            state.log.push("away".to_owned());
            state.out = false;
        })
        .el(&mut group);
    group.el(rune::row().child(menu))
}

fn create(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("create");
    let menu = FabMenu::new(&scheme, "create", &SIGN, "Create", state.out)
        .item(&SIGN, "Text")
        .item(&SIGN, "Drawing")
        .on_toggle(|state: &mut State| state.out = !state.out)
        .on_choose(|state: &mut State, index, _| state.log.push(format!("item {index}")))
        .el(&mut group);
    group.el(rune::row().child(menu))
}

fn message(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("message");
    let message = Snackbar::new(&scheme, "message", "Moved to the archive", state.out)
        .action("Undo", note("undo"))
        .dismiss("Dismiss", |state: &mut State| state.out = false)
        .el(&mut group);
    group.el(rune::row().child(message))
}

/// A slider from 0 to 10 and a switch, on a bar. The value is `page`.
fn controls(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("controls");
    #[expect(clippy::cast_precision_loss, reason = "0 to 10")]
    let slider = Slider::new("level", "Volume", state.page as f32)
        .range(0.0, 10.0)
        .step(1.0)
        .width(204.0)
        .on_change(|state: &mut State, value, done| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "0 to 10"
            )]
            let page = value.round() as usize;
            state.page = page;
            if done {
                state.log.push(format!("{page}"));
            }
        });
    let grid =
        Switch::new("grid", "Grid", state.out).on_press(|state: &mut State| state.out = !state.out);
    let bar = Toolbar::new(&scheme, "bar", "Controls")
        .child(|ground| rune::row().px(8.0).child(slider.on(ground)))
        .child(|ground| grid.on(ground))
        .el(&mut group);
    group.el(rune::row().child(bar))
}

/// All of them on one page.
fn everything(state: &State) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("rest");
    let mut sizes = rune::row().gap(16.0).items_center();
    for (name, size) in [
        ("XS", Size::ExtraSmall),
        ("S", Size::Small),
        ("M", Size::Medium),
        ("L", Size::Large),
    ] {
        let icon = IconButton::new(
            &scheme,
            &format!("icon {name}"),
            &SIGN,
            format!("Icon {name}"),
        )
        .size(size)
        .width(Width::Narrow)
        .on_press(note("icon"));
        let words = Button::new(&scheme, name, name)
            .size(size)
            .icon(&SIGN)
            .color(Role::Tertiary)
            .on_press(note("words"));
        sizes = sizes.child(icon.el(&mut group)).child(words.el(&mut group));
    }
    let spans = Segments::new(&scheme, "span", "Span", state.page)
        .item("Day")
        .icon_item(&SIGN, "Week")
        .on_choose(&mut group, |state: &mut State, page, _| state.page = page);
    let rail = NavigationRail::new(&scheme, "rail", "Places", state.page)
        .item(&SIGN, &SIGN, "One")
        .item(&SIGN, &SIGN, "Two")
        .item(&SIGN, &SIGN, "Three")
        .on_choose(&mut group, |state: &mut State, page, _| state.page = page);
    let compose = Fab::new(&scheme, "compose", &SIGN, "Compose")
        .size(FabSize::Medium)
        .extended()
        .on_press(note("compose"))
        .el(&mut group);
    let at = |x: f32, y: f32, el: El| rune::row().absolute(x, y).child(el);
    let rest = group.el(rune::el()
        .absolute(0.0, 0.0)
        .size(800.0, 900.0)
        .child(at(20.0, 20.0, sizes))
        .child(at(20.0, 140.0, spans))
        .child(at(20.0, 220.0, rail))
        .child(at(140.0, 240.0, compose)));
    rune::el()
        .w_full()
        .h_full()
        .fill(grey(0.6))
        .child(rest)
        .child(at(420.0, 140.0, navigation(state)))
        .child(at(420.0, 240.0, tools(state)))
        .child(at(420.0, 330.0, controls(state)))
        .child(at(140.0, 420.0, message(state)))
        .child(at(20.0, 520.0, more(state)))
        .child(at(420.0, 520.0, create(state)))
}

pub(crate) fn rig(view: fn(&State) -> El, setup: impl FnOnce(&mut State)) -> Option<Rig> {
    let mut rig = Rig::new((800.0, 900.0), 1.0, |state| {
        state.view = view;
        setup(state);
    })?;
    rig.settle();
    Some(rig)
}

pub(crate) fn page(content: El) -> El {
    rune::el()
        .w_full()
        .h_full()
        .fill(grey(0.6))
        .child(rune::row().absolute(200.0, 200.0).child(content))
}

#[test]
fn every_control_has_a_name_and_room_for_a_finger() {
    let controls = [
        "button",
        "radio",
        "switch",
        "slider",
        "menuitem",
        "menuitemradio",
    ];
    for out in [false, true] {
        let Some(mut rig) = rig(everything, |state| state.out = out) else {
            return;
        };
        let (mut seen, mut small) = (0, vec![]);
        for el in rig.stepper.runtime().elements() {
            if !controls.contains(&el.role) || el.inert {
                continue;
            }
            let name = el.accessible_name.clone().unwrap_or_default();
            assert!(!name.is_empty(), "no name: {}", el.path);
            assert!(el.focusable || el.disabled, "no focus: {name}");
            let [x, y, width, height] = el.target;
            if ["Icon XS", "Icon S", "XS", "S"].contains(&&*name) {
                small.push((name, [x + width * 0.5, y + height * 0.5]));
                continue;
            }
            assert!(
                width >= TARGET - 0.1 && height >= TARGET - 0.1,
                "{name}: {width} x {height}"
            );
            seen += 1;
        }
        let issues = rig.stepper.runtime().a11y_audit();
        assert!(issues.is_empty(), "{issues:?}");
        if out {
            // The menu is open, and only its lines are left.
            assert_eq!(seen, 3);
            continue;
        }
        // Glass that is smaller answers beside itself as well.
        assert_eq!(small.len(), 4);
        assert_eq!(seen, 20);
        for (name, [x, y]) in small {
            for [dx, dy] in [[-23.0, 0.0], [23.0, 0.0], [0.0, -23.0], [0.0, 23.0]] {
                click_at(&mut rig, x + dx, y + dy);
                assert_eq!(log(&mut rig).len(), 1, "{name} at {dx} {dy}");
            }
        }
    }
}

#[test]
fn a_toolbar_answers_and_its_action_parts_from_it() {
    let Some(mut rig) = rig(|state| page(tools(state)), |_| {}) else {
        return;
    };
    click(&mut rig, "button", "Next");
    assert_eq!(log(&mut rig), ["next"]);
    click(&mut rig, "button", "Gone");
    assert!(log(&mut rig).is_empty(), "a disabled button answers");
    assert!(rig.stepper.runtime().find_by_role("button", "Add").is_err());
    // The switch is on, and the action comes out.
    click(&mut rig, "button", "Like");
    rig.frames(2);
    assert!(rig.moving());
    rig.settle();
    let [bar, _, wide, _] = rect(&rig, "toolbar", "Tools");
    assert!(rect(&rig, "button", "Add")[0] >= bar + wide + 7.9);
    click(&mut rig, "button", "Add");
    assert_eq!(log(&mut rig), ["add"]);
    // One stop for Tab, and the arrow keys go on, past what is disabled.
    click_at(&mut rig, 700.0, 700.0);
    key(&mut rig, Key::Tab);
    assert_eq!(focused(&rig).as_deref(), Some("Like"));
    key(&mut rig, Key::Right);
    assert_eq!(focused(&rig).as_deref(), Some("Next"));
    key(&mut rig, Key::Enter);
    assert_eq!(log(&mut rig), ["next"]);
    key(&mut rig, Key::Tab);
    assert_eq!(focused(&rig).as_deref(), Some("Add"));
}

#[test]
fn navigation_counts_from_the_side_reading_starts_at() {
    for backward in [false, true] {
        let Some(mut rig) = rig(
            |state| page(navigation(state)),
            |state| state.out = backward,
        ) else {
            return;
        };
        let home = rect(&rig, "radio", "Home")[0];
        let you = rect(&rig, "radio", "You")[0];
        assert_eq!(home > you, backward);
        click(&mut rig, "radio", "You");
        rig.settle();
        assert_eq!(rig.stepper.runtime_mut().state.page, 2);
        key(&mut rig, if backward { Key::Right } else { Key::Left });
        assert_eq!(rig.stepper.runtime_mut().state.page, 1);
        assert_eq!(focused(&rig).as_deref(), Some("Search"));
        // The marker lies under the one that is chosen, and nowhere else.
        rig.settle();
        let picture = rig.picture();
        let corner = |name: &str| {
            let [x, y, _, h] = rect(&rig, "radio", name);
            picture.at(x + 10.0, y + h * 0.5)
        };
        assert_ne!(corner("Search"), corner("You"));
        assert_ne!(corner("Search"), corner("Home"));
    }
}

#[test]
fn a_choice_counts_from_the_side_reading_starts_at() {
    let view = |state: &State| {
        let scheme = scheme(state);
        let mut group = state.glass.group("spans");
        let spans = Segments::new(&scheme, "span", "Span", state.page)
            .item("Day")
            .item("Week")
            .item("Month")
            .right_to_left(state.out)
            .on_choose(&mut group, |state: &mut State, page, _| state.page = page);
        page(group.el(rune::row().child(spans)))
    };
    for backward in [false, true] {
        let Some(mut rig) = rig(view, |state| state.out = backward) else {
            return;
        };
        let day = rect(&rig, "radio", "Day")[0];
        assert_eq!(day > rect(&rig, "radio", "Month")[0], backward);
        for (name, page) in [("Month", 2), ("Day", 0)] {
            click(&mut rig, "radio", name);
            rig.settle();
            assert_eq!(rig.stepper.runtime_mut().state.page, page);
        }
    }
}

/// A bar and connected buttons, in a part of the page that runs from right to left or told to.
fn in_a_corner(state: &State, told: bool) -> El {
    let scheme = scheme(state);
    let mut group = state.glass.group("corner");
    let mut bar = NavigationBar::new(&scheme, "bar", "Places", state.page)
        .item(&SIGN, &SIGN, "Home")
        .item(&SIGN, &SIGN, "Search")
        .item(&SIGN, &SIGN, "You");
    let mut spans = Segments::new(&scheme, "span", "Span", state.page)
        .item("Day")
        .item("Week")
        .item("Whole month");
    if told {
        (bar, spans) = (bar.right_to_left(true), spans.right_to_left(true));
    }
    let bar = bar.on_choose(&mut group, |state: &mut State, page, _| state.page = page);
    let spans = spans.on_choose(&mut group, |state: &mut State, page, _| state.page = page);
    let direction = if told { Direction::Ltr } else { Direction::Rtl };
    let both = [bar, spans].map(|el| rune::row().shrink().dir(direction).child(el));
    page(group.el(rune::col().gap(20.0).items_start().children(both)))
}

/// Nobody has to tell a component in which direction its window is read. It learns that where it is
/// laid out, so it is right from the first frame on and in every one of the marker's way.
#[test]
fn a_choice_sees_the_direction_it_is_laid_out_in() {
    let (Some(mut told), Some(mut sees)) = (
        rig(|state| in_a_corner(state, true), |_| ()),
        rig(|state| in_a_corner(state, false), |_| ()),
    ) else {
        return;
    };
    assert!(told.picture() == sees.picture(), "at rest");
    let day = rect(&sees, "radio", "Day")[0];
    assert!(day > rect(&sees, "radio", "Whole month")[0]);
    for name in ["You", "Day", "Whole month"] {
        for rig in [&mut told, &mut sees] {
            click(rig, "radio", name);
        }
        for frame in 0..30 {
            told.frames(1);
            sees.frames(1);
            assert!(told.picture() == sees.picture(), "{name}, frame {frame}");
        }
        assert_eq!(
            sees.stepper.runtime_mut().state.page,
            usize::from(name != "Day") * 2
        );
    }
    // The next one lies to the left, for the keys as well.
    click(&mut sees, "radio", "Day");
    key(&mut sees, Key::Left);
    assert_eq!(sees.stepper.runtime_mut().state.page, 1);
}

#[test]
fn a_slider_follows_the_hand_and_the_keys() {
    let Some(mut rig) = rig(|state| page(controls(state)), |state| state.page = 5) else {
        return;
    };
    let [x, y, w, h] = rect(&rig, "slider", "Volume");
    assert!((w - 204.0).abs() < 0.1 && h >= TARGET, "{w} x {h}");
    let middle = y + h * 0.5;
    // Its middle goes from 2 to 202, so that 20 points are one step.
    let at = |value: f32| x + 2.0 + value * 20.0;
    let value = |rig: &mut Rig| {
        rig.frames(2);
        rig.stepper.runtime_mut().state.page
    };
    // Taken a little beside its middle, it does not jump, and keeps that distance.
    rig.stepper
        .runtime_mut()
        .pointer_move(at(5.0) + 7.0, middle);
    rig.stepper
        .runtime_mut()
        .pointer_down(at(5.0) + 7.0, middle);
    assert_eq!(value(&mut rig), 5);
    rig.stepper
        .runtime_mut()
        .pointer_move(at(8.0) + 12.0, middle);
    assert_eq!(value(&mut rig), 8, "the distance is kept");
    assert!(log(&mut rig).is_empty(), "it is still held");
    rig.stepper.runtime_mut().pointer_up(at(8.0) + 12.0, middle);
    assert_eq!(log(&mut rig), ["8"]);
    // A press beside it brings it there.
    click_at(&mut rig, at(2.0), middle);
    assert_eq!(log(&mut rig), ["2"]);
    // Escape takes a drag back.
    rig.stepper.runtime_mut().pointer_down(at(6.0), middle);
    assert_eq!(value(&mut rig), 6);
    key(&mut rig, Key::Escape);
    assert_eq!(value(&mut rig), 2);
    rig.stepper.runtime_mut().pointer_up(at(6.0), middle);
    rig.frames(2);
    for (pressed, wanted) in [
        (Key::Right, 3),
        (Key::Up, 4),
        (Key::Left, 3),
        (Key::End, 10),
        (Key::Right, 10),
        (Key::Home, 0),
    ] {
        key(&mut rig, pressed.clone());
        assert_eq!(value(&mut rig), wanted, "{pressed:?}");
    }
    key(&mut rig, Key::Tab);
    assert_eq!(focused(&rig).as_deref(), Some("Grid"));
    key(&mut rig, Key::Text(" ".to_owned()));
    assert!(rig.stepper.runtime_mut().state.out, "the switch is on");
}

#[test]
fn a_slider_begins_at_the_right_where_reading_does() {
    let view = |state: &State| page(rune::row().dir(Direction::Rtl).child(controls(state)));
    let Some(mut rig) = rig(view, |state| state.page = 2) else {
        return;
    };
    let [x, y, w, h] = rect(&rig, "slider", "Volume");
    // Drawn: the strong part of the track is at the right.
    let picture = rig.picture();
    // Beside the line on which the ticks are.
    let level = |share: f32| picture.level(x + w * share, y + h * 0.5 - 5.0);
    assert!(
        level(0.9) + 40.0 < level(0.5),
        "{} {}",
        level(0.9),
        level(0.5)
    );
    click_at(&mut rig, x + w * 0.2, y + h * 0.5);
    rig.frames(2);
    assert_eq!(rig.stepper.runtime_mut().state.page, 8);
    key(&mut rig, Key::Left);
    assert_eq!(rig.stepper.runtime_mut().state.page, 9);
}

#[test]
fn a_menu_takes_the_keys_and_gives_them_back() {
    let Some(mut rig) = rig(|state| page(more(state)), |_| {}) else {
        return;
    };
    assert!(rig.stepper.runtime().find_by_role("menu", "").is_err());
    key(&mut rig, Key::Tab);
    assert_eq!(focused(&rig).as_deref(), Some("More"));
    key(&mut rig, Key::Enter);
    rig.settle();
    assert_eq!(focused(&rig).as_deref(), Some("Rename"));
    // Past the line that is disabled.
    key(&mut rig, Key::Down);
    assert_eq!(focused(&rig).as_deref(), Some("Delete"));
    key(&mut rig, Key::Enter);
    assert_eq!(log(&mut rig), ["line 2"]);
    rig.settle();
    assert_eq!(focused(&rig).as_deref(), Some("More"));
    key(&mut rig, Key::Enter);
    rig.settle();
    key(&mut rig, Key::Escape);
    assert_eq!(log(&mut rig), ["away"]);
    rig.settle();
    assert_eq!(focused(&rig).as_deref(), Some("More"));
    // A press beside it closes it as well, and one on a disabled line does nothing.
    click(&mut rig, "button", "More");
    rig.settle();
    click(&mut rig, "menuitem", "Move");
    assert_eq!(log(&mut rig), [""; 0]);
    click_at(&mut rig, 700.0, 700.0);
    assert_eq!(log(&mut rig), ["away"]);
    rig.settle();
    assert!(!rig.stepper.runtime_mut().state.out);
}

#[test]
fn the_actions_of_a_floating_button_come_and_go() {
    let Some(mut rig) = rig(|state| page(create(state)), |_| {}) else {
        return;
    };
    assert!(
        rig.stepper
            .runtime()
            .find_by_role("menuitem", "Text")
            .is_err()
    );
    click(&mut rig, "button", "Create");
    rig.settle();
    click(&mut rig, "menuitem", "Text");
    assert_eq!(log(&mut rig), ["item 0"]);
    let [_, first, _, high] = rect(&rig, "menuitem", "Text");
    let [_, second, ..] = rect(&rig, "menuitem", "Drawing");
    assert!((second - first - high - 8.0).abs() < 0.1);
    key(&mut rig, Key::Escape);
    assert!(!rig.stepper.runtime_mut().state.out);
    rig.settle();
    assert!(
        rig.stepper
            .runtime()
            .find_by_role("menuitem", "Text")
            .is_err()
    );
}

/// Material's own menu is out within about a quarter of a second (see `FabMenu`).
#[test]
fn the_actions_of_a_floating_button_do_not_keep_one_waiting() {
    let Some(mut rig) = rig(|state| page(create(state)), |_| {}) else {
        return;
    };
    let before = rig.picture();
    click(&mut rig, "button", "Create");
    rig.stepper.runtime_mut().pointer_move(700.0, 700.0);
    rig.frames(20);
    let soon = rig.picture();
    rig.settle();
    let end = rig.picture();
    let mut worst = 0;
    for name in ["Text", "Drawing"] {
        let [x, y, w, h] = rect(&rig, "menuitem", name);
        let points = (1_u8..8).map(|step| x + w * f32::from(step) / 8.0);
        for x in points {
            let at = |picture: &Picture| picture.at(x, y + h * 0.25);
            let far = |a: [u8; 3], b: [u8; 3]| {
                a.iter()
                    .zip(b)
                    .map(|(a, b)| a.abs_diff(b))
                    .max()
                    .unwrap_or(0)
            };
            assert!(far(at(&before), at(&end)) > 4, "{name} is not there");
            worst = worst.max(far(at(&soon), at(&end)));
        }
    }
    assert!(
        worst <= 6,
        "a third of a second later it is still {worst} off"
    );
}

#[test]
fn a_message_is_heard_answered_and_gone() {
    let Some(mut rig) = rig(|state| page(message(state)), |state| state.out = true) else {
        return;
    };
    let mut all = rig.stepper.runtime().elements().into_iter();
    let status = all.find(|el| el.role == "status").unwrap();
    let [_, _, _, high] = status.rect;
    assert!((high - 48.0).abs() < 0.1, "{high}");
    click(&mut rig, "button", "Undo");
    assert_eq!(log(&mut rig), ["undo"]);
    click(&mut rig, "button", "Dismiss");
    rig.settle();
    assert!(
        rig.stepper
            .runtime()
            .find_by_role("button", "Undo")
            .is_err()
    );
}

/// The least contrast between what is drawn at a point and around it.
pub(crate) fn stands_out(picture: &Picture, at: [f32; 2], around: &[[f32; 2]]) -> f32 {
    let own = picture.colour(at[0], at[1]);
    around
        .iter()
        .map(|[x, y]| contrast(own, picture.colour(at[0] + x, at[1] + y)))
        .fold(f32::MAX, f32::min)
}

#[test]
fn what_lies_on_glass_can_be_seen_over_white_and_over_black() {
    let white = |state: &State| page(controls(state)).fill(Color::WHITE);
    let black = |state: &State| page(controls(state)).fill(Color::BLACK);
    let views: [fn(&State) -> El; 2] = [white, black];
    for view in views {
        for round in [0, 1] {
            for strength in [0.0, 0.5, 1.0] {
                for increased_contrast in [false, true] {
                    let env = Env {
                        strength,
                        increased_contrast,
                        ..Env::default()
                    };
                    let Some(mut rig) = rig(view, |state| {
                        state.env = Some(env);
                        state.round = round;
                        state.page = 5;
                    }) else {
                        return;
                    };
                    let [x, y, w, h] = rect(&rig, "slider", "Volume");
                    let (middle, line) = (x + w * 0.5, y + h * 0.5);
                    let picture = rig.picture();
                    let handle = stands_out(&picture, [middle, line], &[[-5.0, 0.0], [5.0, 0.0]]);
                    let track =
                        stands_out(&picture, [x + 40.0, line], &[[0.0, -14.0], [0.0, 14.0]]);
                    let [x, y, w, h] = rect(&rig, "switch", "Grid");
                    let outline =
                        stands_out(&picture, [x + w * 0.5, y + h * 0.5 - 15.0], &[[0.0, -5.0]]);
                    for (name, seen) in [("handle", handle), ("track", track), ("outline", outline)]
                    {
                        assert!(
                            seen >= 3.0,
                            "{name}: {seen} at {strength}, theme {round}, {increased_contrast}"
                        );
                    }
                }
            }
        }
    }
}

/// Everything on the page, by its place in the tree, without what a selection lays out itself.
fn places(rig: &Rig) -> Vec<(String, String, [f32; 4])> {
    let all = rig.stepper.runtime().elements();
    let islands: Vec<String> = all
        .iter()
        .filter(|el| el.role == "radiogroup")
        .filter_map(|el| el.path.rsplit_once('/').map(|(above, _)| above.to_owned()))
        .collect();
    all.into_iter()
        .filter(|el| !islands.iter().any(|island| el.path.starts_with(&**island)))
        .map(|el| (el.path, el.text.unwrap_or(el.role.to_owned()), el.rect))
        .collect()
}

#[test]
fn every_component_turns_with_the_direction_of_the_view() {
    type View = fn(&State) -> El;
    let turned: [(View, View); 4] = [
        (everything, |state| everything(state).dir(Direction::Rtl)),
        (grouped, |state| grouped(state).dir(Direction::Rtl)),
        (split, |state| split(state).dir(Direction::Rtl)),
        (search, |state| search(state).dir(Direction::Rtl)),
    ];
    for ((view, turned), out) in turned
        .into_iter()
        .flat_map(|two| [(two, false), (two, true)])
    {
        let (Some(one), Some(other)) = (
            rig(view, |state| state.out = out),
            rig(turned, |state| state.out = out),
        ) else {
            return;
        };
        let (one, other) = (places(&one), places(&other));
        assert_eq!(one.len(), other.len());
        for ((path, name, a), (other_path, _, b)) in one.iter().zip(&other) {
            assert_eq!(path, other_path);
            let mirrored = 800.0 - a[0] - a[2];
            assert!(
                (mirrored - b[0]).abs() < 1.01 && (a[1] - b[1]).abs() < 0.01,
                "{name} at {path}: {a:?} became {b:?}"
            );
        }
    }
}

/// Steps from what is drawn now to rest. Where both pictures are the same, the ones in between have
/// to be so too: what fades keeps to its place, and what travels is seen on its way.
fn fades(rig: &mut Rig, change: impl FnOnce(&mut State) + 'static, name: &str) {
    let before = rig.picture();
    rig.stepper.update(|state, _| change(state));
    let mut film = vec![];
    for _ in 0..12 {
        rig.frames(1);
        film.push(rig.picture());
    }
    rig.settle();
    let after = rig.picture();
    assert!(before != after, "{name}: nothing happens");
    let near = |a: [u8; 3], b: [u8; 3], by: u8| (0..3).all(|c| a[c].abs_diff(b[c]) <= by);
    for (frame, picture) in film.iter().enumerate() {
        // Where `page` puts it.
        for y in 180..520 {
            for x in 180..600 {
                let (a, b) = (before.pixel(x, y), after.pixel(x, y));
                let now = picture.pixel(x, y);
                assert!(
                    !near(a, b, 2) || near(now, a, 30),
                    "{name}: {a:?} was {now:?} at {x}, {y} in frame {frame}"
                );
            }
        }
    }
}

/// Rune moves what stands on the glass, and knows only what the system wants.
#[test]
fn a_switch_glides_unless_the_app_asks_for_less_motion() {
    for reduced_motion in [false, true] {
        let Some(mut rig) = rig(
            |state| page(controls(state)),
            |state| {
                state.env = Some(Env {
                    reduced_motion,
                    ..Env::default()
                });
            },
        ) else {
            return;
        };
        let [x, y, _, h] = rect(&rig, "switch", "Grid");
        click(&mut rig, "switch", "Grid");
        rig.stepper.runtime_mut().pointer_move(700.0, 700.0);
        rig.frames(2);
        // Where the handle was there is track already, or it is still on its way. Colours fade.
        let picture = rig.picture();
        let gone = picture.at(x + 12.0, y + h * 0.5) == picture.at(x + 4.0, y + h * 0.5);
        assert_eq!(gone, reduced_motion);
    }
}

#[test]
fn nothing_travels_where_motion_is_reduced() {
    let spans = |state: &State| {
        let scheme = scheme(state);
        let mut group = state.glass.group("spans");
        let spans = Segments::new(&scheme, "span", "Span", state.page)
            .item("Day")
            .item("Week")
            .on_choose(&mut group, |state: &mut State, page, _| state.page = page);
        page(group.el(rune::row().child(spans)))
    };
    let views: [(&str, View); 7] = [
        ("toolbar", |state| page(tools(state))),
        ("navigation", |state| page(navigation(state))),
        ("menu", |state| page(more(state))),
        ("actions", |state| page(create(state))),
        ("message", |state| page(message(state))),
        ("controls", |state| page(controls(state))),
        ("segments", spans),
    ];
    for (name, view) in views {
        let Some(mut rig) = rig(view, |state| {
            state.env = Some(Env {
                reduced_motion: true,
                ..Env::default()
            });
        }) else {
            return;
        };
        if name != "segments" && name != "navigation" {
            fades(&mut rig, |state| state.out = true, name);
            fades(&mut rig, |state| state.out = false, name);
        }
        if ["segments", "navigation", "controls"].contains(&name) {
            fades(&mut rig, |state| state.page = 1, name);
        }
    }
}

#[test]
fn at_rest_no_component_asks_for_a_frame() {
    for reduced_motion in [false, true] {
        for out in [false, true] {
            let Some(mut rig) = rig(everything, |state| {
                state.out = out;
                state.env = Some(Env {
                    reduced_motion,
                    ..Env::default()
                });
            }) else {
                return;
            };
            rig.frames(60);
            let runtime = rig.stepper.runtime();
            assert!(!runtime.animating(), "{reduced_motion} {out}");
            assert_eq!(runtime.next_wake(), None, "{reduced_motion} {out}");
            assert!(!rig.moving());
            let views = rig.stepper.runtime_mut().state.views.get();
            rig.frames(10);
            assert_eq!(rig.stepper.runtime_mut().state.views.get(), views);
        }
    }
}

#[test]
fn a_place_answers_the_pointer_before_it_is_pressed() {
    for round in [0, 1] {
        for increased_contrast in [false, true] {
            let Some(mut rig) = rig(
                |state| page(navigation(state)),
                |state| {
                    state.round = round;
                    state.env = Some(Env {
                        increased_contrast,
                        ..Env::default()
                    });
                },
            ) else {
                return;
            };
            let before = rig.picture();
            let spot = |rig: &Rig, name: &str| {
                let [x, y, _, h] = rect(rig, "radio", name);
                (x + 10.0, y + h * 0.5)
            };
            let (home, search) = (spot(&rig, "Home"), spot(&rig, "Search"));
            // Over the one that is chosen nothing changes.
            for (over, answers) in [(home, false), (search, true)] {
                rig.stepper.runtime_mut().pointer_move(over.0, over.1);
                rig.frames(30);
                let picture = rig.picture();
                assert_eq!(
                    picture.at(over.0, over.1) != before.at(over.0, over.1),
                    answers
                );
            }
            // The icon is a square of the ink, and is still read.
            let picture = rig.picture();
            let [x, y, w, _] = rect(&rig, "radio", "Search");
            let seen = stands_out(
                &picture,
                [x + w * 0.5, y + 18.0],
                &[[-20.0, 0.0], [20.0, 0.0]],
            );
            assert!(seen >= 4.5, "{seen}");
            assert_eq!(
                picture.at(search.0, search.1),
                picture.at(x + w - 10.0, search.1)
            );
            rig.stepper.runtime_mut().pointer_move(700.0, 700.0);
            rig.frames(30);
            assert!(rig.picture() == before, "it does not go back");
        }
    }
}

#[test]
fn a_message_is_in_strong_ink() {
    for dark in [false, true] {
        for seed in [0x0067_50a4, 0x0038_6a20, 0x00ff_e000] {
            let scheme = Seed::new(Color::srgb(seed)).scheme(dark);
            for (name, ink, least) in [
                ("words", scheme.surface, 12.0),
                ("action", scheme.inverse_primary, 5.0),
            ] {
                let seen = contrast(ink, scheme.inverse_surface);
                assert!(seen >= least, "{name}: {seen}, {seed:x}, {dark}");
            }
        }
    }
    let views: [fn(&State) -> El; 2] = [
        |state| page(message(state)).fill(Color::WHITE),
        |state| page(message(state)).fill(Color::BLACK),
    ];
    for view in views {
        for round in [0, 1] {
            let Some(mut rig) = rig(view, |state| {
                state.out = true;
                state.round = round;
            }) else {
                return;
            };
            let undo = rect(&rig, "button", "Undo");
            let picture = rig.picture();
            // The strongest pixel of the words against the glass beside them.
            let strongest = |[x, y, w, h]: [f32; 4]| {
                let ground = picture.colour(x + w * 0.5, y + 6.0);
                let mut best = 0.0_f32;
                for row in 10..38_u8 {
                    for step in 0..200_u8 {
                        let at = x + w * (f32::from(step) + 0.5) / 200.0;
                        let ink = picture.colour(at, y + h * 0.5 - 24.0 + f32::from(row));
                        best = best.max(contrast(ground, ink));
                    }
                }
                best
            };
            let words = strongest([undo[0] - 180.0, undo[1], 120.0, undo[3]]);
            let action = strongest([undo[0] + 12.0, undo[1], undo[2] - 24.0, undo[3]]);
            eprintln!("{round}: words {words}, action {action}");
            assert!(words > 7.0, "{words}");
            assert!(action > 5.0 && action < words - 1.0, "{action}");
        }
    }
}

/// The ground of a piece must not be translucent under words, whatever is asked of it.
#[test]
fn a_ground_is_solid() {
    let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(false);
    let state = State::default();
    let ink = rune::Live::new(Color::BLACK);
    let ground = Ground::new(&scheme, &state.glass, scheme.glass(), &ink);
    let (fill, on) = ground.chosen(Role::Secondary);
    for color in [ground.fill(0.1), ground.quiet(), ground.line(), fill, on] {
        assert!((color.a - 1.0).abs() < 1e-6);
    }
}
