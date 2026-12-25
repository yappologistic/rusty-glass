//! What README promises to the eye, for every component, over any page: read from the pixels.

use rune::{Color, Cx, El, Key};
use rusty_glass::material3::{Seed, Style};
use rusty_glass::{Env, Glass, Selection};

use crate::audit_life::{KINDS, Kind, Window, part, view};
use crate::history::{Bare, FRAME, SIZE, below};
use crate::rig::{Dice, grey};

fn light([r, g, b]: [u8; 3]) -> f32 {
    let linear = |v: u8| Color::srgb(u32::from(v)).b;
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn pixels(picture: &[u8]) -> impl Iterator<Item = [u8; 3]> {
    picture
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[b, g, r, _]| [*r, *g, *b])
}

/// A window with one component that shows all it has.
fn window(dice: &mut Dice, kind: Kind) -> Window {
    let pages = [Color::WHITE, Color::BLACK, dice.colour()];
    let mut one = part(dice, 0);
    one.kind = kind;
    (one.out, one.there, one.disabled) = (kind != Kind::Buttons || dice.next() < 0.5, true, false);
    one.count = 3 + below(dice, 2);
    one.size = below(dice, 3);
    (one.width, one.range, one.step) = (None, None, None);
    one.value = 0.4;
    let seed = Seed::new(dice.colour()).style(Style::ALL[below(dice, 6)]);
    Window {
        parts: vec![one],
        dark: dice.next() < 0.5,
        seed: Some(seed.contrast([-1.0, 0.0, 0.0, 0.5, 1.0][below(dice, 5)])),
        page: Some(pages[below(dice, 3)]),
        env: Env {
            reduced_motion: true,
            reduced_transparency: dice.next() < 0.2,
            increased_contrast: dice.next() < 0.3,
            show_borders: dice.next() < 0.3,
            strength: [0.0, 0.5, 0.75, 1.0][below(dice, 4)],
            ring: [Color::BLACK, Color::WHITE][below(dice, 2)],
            ..Env::default()
        },
        ..Window::default()
    }
}

/// How much of a ring the keyboard draws, at the control where it is least. 1 is what WCAG 2.2 asks
/// for (2.4.13): as many pixels as a line 2 points thick around the control has, and 3 to 1 between
/// the two states. <https://www.w3.org/TR/WCAG22/#focus-appearance>
#[expect(clippy::cast_precision_loss, reason = "pixels of a small window")]
fn ring<S: Default + 'static>(rig: &mut Bare<S>) -> f32 {
    rig.rest();
    let rest = rig.paint(0.0, true);
    let mut least = f32::MAX;
    for _ in 0..4 {
        rig.key(Key::Tab);
        rig.frame(FRAME);
        rig.rest();
        let elements = rig.runtime.elements();
        let Some(el) = elements.iter().find(|el| el.focused) else {
            continue;
        };
        let [x, y, w, h] = el.rect;
        if x < 4.0 || y < 4.0 || x + w > SIZE.0 - 4.0 || y + h > SIZE.1 - 4.0 {
            continue;
        }
        let picture = rig.paint(0.0, true);
        let changed = pixels(&rest)
            .zip(pixels(&picture))
            .filter(|(a, b)| contrast(*a, *b) >= 3.0)
            .count();
        least = least.min(changed as f32 / (2.0 * (w + h)));
    }
    least
}

/// A round button has less of an outline than the box around it.
const ROUND: f32 = 0.75;

#[test]
fn the_focus_ring_shows() {
    for seed in 0..60 {
        let mut dice = Dice::new(seed);
        let kind = KINDS[below(&mut dice, KINDS.len())];
        let state = window(&mut dice, kind);
        let about = format!("{:?} {:?} {}", state.env, state.page, state.dark);
        let shown = ring(&mut Bare::new(state, view, |state| &state.stage));
        assert!(shown >= ROUND, "{seed}: {shown} of {kind:?} in {about}");
    }
}

/// Choices without a word about the ring, on dark glass if `dark`.
fn choices(state: &Window, _: &mut Cx<Window>) -> El {
    state.stage.set_env(state.env);
    let (tint, ink) = if state.dark {
        (Color::BLACK, Color::WHITE)
    } else {
        (Color::WHITE, Color::BLACK)
    };
    let mut group = state.stage.group("bar");
    let bar = group.piece("bar", Glass::regular(tint, ink));
    let choices = Selection::new(&state.stage, "bar", Some(1), &bar.ink())
        .marker(ink, tint)
        .cell(80.0, "One", |_| rune::el())
        .cell(80.0, "Two", |_| rune::el())
        .on_choose(|_: &mut Window, _, _| {});
    let bar = bar.pill().size(168.0, 48.0).child(choices).el();
    let place = rune::row().absolute(40.0, 40.0).child(group.el(bar));
    rune::el().w_full().h_full().fill(grey(0.5)).child(place)
}

#[test]
fn choices_without_a_colour_for_their_ring_have_one_that_shows() {
    for dark in [false, true] {
        for page in [Color::BLACK, Color::WHITE] {
            let mut state = Window {
                dark,
                ..Window::default()
            };
            state.env.ring = page;
            let shown = ring(&mut Bare::new(state, choices, |state| &state.stage));
            // Where the wide stroke is lost, the narrow one is left.
            assert!(shown >= ROUND * 0.5, "{shown} on {dark} with {page:?}");
        }
    }
}
