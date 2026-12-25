//! What an app may do to a component that nobody thought of. Most of it runs without a graphics card.

use rune::{Color, Cx, El, Icon, Key};
use rusty_glass::Stage;
use rusty_glass::components::{IconButton, Menu, MenuItem, Segments, Toolbar};
use rusty_glass::material3::{Scheme, Seed};

use crate::history::{Bare, FRAME, SIZE};
use crate::rig::grey;

static SIGN: Icon = Icon {
    name: "sign",
    view: 24.0,
    body: r#"<path d="M5 5h14v14H5z"/>"#,
};

fn scheme(dark: bool) -> Scheme {
    Seed::new(Color::srgb(0x0067_50a4)).scheme(dark)
}

fn focused<S>(rig: &Bare<S>) -> Option<String> {
    let mut all = rig.runtime.elements().into_iter();
    all.find(|el| el.focused).and_then(|el| el.accessible_name)
}

fn rect<S>(rig: &Bare<S>, role: &str, name: &str) -> [f32; 4] {
    rig.runtime
        .find_by_role(role, name)
        .unwrap_or_else(|_| panic!("no {role} {name}"))
        .rect
}

/// Red, green and blue at a point of a picture.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a point in a small window"
)]
fn at(pixels: &[u8], x: f32, y: f32) -> [u8; 3] {
    let at = (y as usize * SIZE.0 as usize + x as usize) * 4;
    [pixels[at + 2], pixels[at + 1], pixels[at]]
}

/// Whether two pictures are the same left of the middle, and right of it.
fn halves(a: &[u8], b: &[u8]) -> [bool; 2] {
    let same = |from: usize, to: usize| {
        let [a, b] = [a, b].map(|all| all.as_chunks::<{ 360 * 4 }>().0);
        let part = from * 4..to * 4;
        a.iter()
            .zip(b)
            .all(|(a, b)| a[part.clone()] == b[part.clone()])
    };
    [same(0, 180), same(180, 360)]
}

#[derive(Default)]
struct Twins {
    stage: Stage,
    page: usize,
    open: usize,
}

/// Two groups that are the same but for their own keys: a toolbar, a button of glass, three choices
/// and a menu each. `page` is the choice of the first, and the second stays at its last one.
fn twins(state: &Twins, _: &mut Cx<Twins>) -> El {
    let scheme = scheme(false);
    let mut page = rune::el().w_full().h_full().fill(grey(0.6));
    for (index, name) in ["left", "right"].into_iter().enumerate() {
        let chosen = [state.page, 2][index];
        let mut group = state.stage.group(name);
        let button = |key: &str| {
            IconButton::new(&scheme, key, &SIGN, format!("{key} {name}"))
                .on_press(|_: &mut Twins| {})
        };
        let bar = Toolbar::new(&scheme, "bar", "Bar").item(button("tool"));
        let bar = bar.el(&mut group);
        let glass = button("glass").el(&mut group);
        let spans = Segments::new(&scheme, "span", "Span", chosen)
            .item(format!("a {name}"))
            .item(format!("b {name}"))
            .item(format!("c {name}"))
            .item_width(50.0)
            .on_choose(&mut group, |state: &mut Twins, page, _| state.page = page);
        let more = button("more").on_press(move |state: &mut Twins| state.open = index + 1);
        let menu = Menu::new(&scheme, "menu", more, state.open == index + 1)
            .width(140.0)
            .item(MenuItem::new(format!("line {name}")))
            .on_dismiss(|state: &mut Twins| state.open = 0)
            .el(&mut group);
        let row = rune::row().gap(16.0).child(bar).child(glass);
        let column = rune::col().gap(8.0).child(row).child(spans).child(menu);
        let left = [10.0, 190.0][index];
        page = page.child(rune::row().absolute(left, 8.0).child(group.el(column)));
    }
    page
}

/// A key tells a piece from the others in its group, and need not be the only one in the window.
#[test]
fn groups_may_use_the_same_keys() {
    let mut rig = Bare::new(Twins::default(), twins, |state| &state.stage);
    rig.rest();
    let rest = rig.paint(0.0, true);
    // The markers stand where each of them says.
    let marker = |name: &str| {
        let [x, y, w, h] = rect(&rig, "radio", name);
        at(&rest, x + w * 0.5, y + h * 0.5 - 14.0)
    };
    assert_eq!(marker("a left"), marker("c right"));
    assert_ne!(marker("a left"), marker("c left"));
    // The keyboard and the pointer show in one of the two.
    for side in 0..2 {
        for name in ["tool", "glass", "choice", "more"] {
            rig.key(Key::Tab);
            rig.rest();
            let same = halves(&rest, &rig.paint(0.0, true));
            assert_eq!(same, [side == 1, side == 0], "the ring of {name}");
        }
    }
    let [_, y, _, h] = rect(&rig, "radio", "b left");
    rig.runtime.pointer_move(350.0, 230.0);
    rig.runtime.pointer_down(350.0, 230.0);
    rig.runtime.pointer_up(350.0, 230.0);
    rig.rest();
    let still = rig.paint(0.0, true);
    for (name, same) in [("b left", [false, true]), ("b right", [true, false])] {
        let [x, _, w, _] = rect(&rig, "radio", name);
        rig.runtime.pointer_move(x + w * 0.5, y + h * 0.5);
        rig.rest();
        let picture = rig.paint(0.0, true);
        assert_eq!(halves(&still, &picture), same, "the pointer on {name}");
    }
}

#[test]
fn a_menu_gives_the_keyboard_back_to_its_own_button() {
    let mut rig = Bare::new(Twins::default(), twins, |state| &state.stage);
    rig.rest();
    for _ in 0..8 {
        rig.key(Key::Tab);
        rig.frame(FRAME);
    }
    assert_eq!(focused(&rig).as_deref(), Some("more right"));
    rig.key(Key::Enter);
    rig.rest();
    assert_eq!(focused(&rig).as_deref(), Some("line right"));
    rig.key(Key::Escape);
    rig.rest();
    assert_eq!(focused(&rig).as_deref(), Some("more right"));
}
