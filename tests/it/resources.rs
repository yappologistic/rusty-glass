//! What the glass holds on the graphics device, and what it may read there.

use rune::compose::CacheTrim;
use rune::{Color, El};

use crate::rig::{Rig, State};

const SIZE: (f32, f32) = (420.0, 300.0);

/// Upright stripes, so that a lens that looks somewhere else shows something else.
fn stripes() -> El {
    let colours = [
        0x00ef_476f,
        0x00ff_d166,
        0x0006_d6a0,
        0x0011_8ab2,
        0x0007_3b4c,
    ];
    let stripe = |colour| rune::el().size(7.0, SIZE.1).fill(Color::srgb(colour));
    let row = rune::row().children(colours.into_iter().cycle().take(60).map(stripe));
    row.absolute(0.0, 0.0)
}

fn window(children: impl IntoIterator<Item = El>) -> El {
    rune::el()
        .w_full()
        .h_full()
        .child(stripes())
        .children(children)
}

/// A button by itself in a wide group, and on page 1 with another one far away in it.
fn company(state: &State) -> El {
    let mut group = state.glass.group("company");
    let mut place = |key: &str, x: f32| {
        let piece = group.piece(key, state.quiet).size(48.0, 48.0).pill();
        piece.el().absolute(x, 100.0)
    };
    let mut all = vec![place("near", 90.0)];
    if state.page == 1 {
        all.push(place("far", 340.0));
    }
    let whole = rune::el().w_full().h_full().children(all);
    let glass = group.el(whole).absolute(0.0, 0.0).w_full().h_full();
    window([glass])
}

/// Four groups: of all shapes on page 0, of one size on page 1, and none on page 2.
fn several(state: &State) -> El {
    let sizes = match state.page {
        0 => [(360.0, 40.0), (40.0, 220.0), (48.0, 48.0), (200.0, 90.0)],
        1 => [(80.0, 40.0); 4],
        _ => return window([]),
    };
    let groups = sizes.into_iter().zip(0_u8..).map(|((w, h), index)| {
        let mut group = state.glass.group(&format!("group {index}"));
        let piece = group.piece("one", state.quiet).size(w, h).radius(20.0);
        let piece = piece.el();
        let glass = group.el(piece);
        let at = f32::from(index) * 20.0;
        rune::row().absolute(30.0 + at, 30.0 + at).child(glass)
    });
    window(groups)
}

/// A menu that comes out of a button.
fn menu(state: &State) -> El {
    let mut group = state.glass.group("menu");
    let button = group.piece("button", state.quiet).size(48.0, 48.0).pill();
    let button = button.el();
    let list = group.piece("list", state.quiet).size(200.0, 180.0);
    let list = list.radius(16.0).behind("button").opens().shown(state.out);
    let column = rune::col().gap(8.0).child(button).child(list.el());
    window([rune::row().absolute(30.0, 30.0).child(group.el(column))])
}

/// One piece over everything and far beyond it.
fn vast(state: &State) -> El {
    let mut group = state.glass.group("vast");
    let piece = group.piece("one", state.quiet).size(20_000.0, 9_000.0);
    let piece = piece.radius(300.0).el();
    window([rune::row().absolute(-500.0, -40.0).child(group.el(piece))])
}

fn bytes(rig: &Rig) -> u64 {
    rig.pass.borrow().texture_bytes()
}

/// Two chains in half floats that cover `w` by `h` pixels at half the size.
fn chains(w: u64, h: u64) -> u64 {
    let half = |v: u64| (v / 2).next_multiple_of(32);
    half(w) * half(h) * 8 * 2 * 4 / 3
}

mod screens {
    use super::*;

    /// The rim of a small piece shows what lies on its other side and beyond. That has to be the
    /// picture there, wherever the other pieces of the group are.
    #[test]
    fn what_a_lens_shows_does_not_depend_on_other_pieces() {
        for scale in [1.0, 2.0] {
            let shot = |page| {
                let mut rig = Rig::new(SIZE, scale, |s| {
                    s.view = company;
                    s.page = page;
                })?;
                rig.settle();
                Some(rig.picture())
            };
            let (Some(alone), Some(with)) = (shot(0), shot(1)) else {
                return;
            };
            for y in 0..200_u16 {
                for x in 0..240_u16 {
                    let (x, y) = (f32::from(x), f32::from(y));
                    let (a, b) = (alone.at(x, y), with.at(x, y));
                    let same = a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
                    assert!(same, "{a:?} and {b:?} at {x}, {y} and scale {scale}");
                }
            }
        }
    }

    #[test]
    fn groups_of_one_size_share_their_textures() {
        let Some(mut rig) = Rig::new(SIZE, 1.0, |s| {
            s.view = several;
            s.page = 1;
        }) else {
            return;
        };
        rig.frames(250);
        let held = bytes(&rig);
        // The piece, what its lens reads around it, and the grid on both sides.
        assert!(held <= chains(80 + 2 * 64, 40 + 2 * 64), "{held}");
    }

    /// A window at rest draws no frame in which textures could go by themselves.
    #[test]
    fn a_window_at_rest_gives_back_what_it_does_not_show() {
        let Some(mut rig) = Rig::new(SIZE, 1.0, |s| s.view = several) else {
            return;
        };
        let trim = |rig: &Rig, trim| rig.pass.borrow_mut().trim_caches(trim);
        let held = bytes(&rig);
        assert!(held > 0);
        assert!(!trim(&rig, CacheTrim::Rest { all: false }), "it is shown");
        assert_eq!(bytes(&rig), held);
        rig.stepper.update(|state, _| state.page = 2);
        rig.frames(1);
        assert!(trim(&rig, CacheTrim::Rest { all: false }));
        assert_eq!(bytes(&rig), 0);
        rig.stepper.update(|state, _| state.page = 0);
        rig.frames(1);
        assert!(trim(&rig, CacheTrim::Rest { all: true }));
        assert_eq!(bytes(&rig), 0);
        rig.frames(1);
        assert_eq!(bytes(&rig), held);
        assert!(trim(&rig, CacheTrim::MemoryWarning { all: false }));
        assert_eq!(bytes(&rig), 0);
    }

    #[test]
    fn a_menu_that_opens_again_finds_its_textures() {
        let Some(mut rig) = Rig::new(SIZE, 1.0, |s| s.view = menu) else {
            return;
        };
        let mut most = 0;
        for round in 0..6 {
            rig.stepper.update(|state, _| state.out = !state.out);
            for _ in 0..30 {
                rig.frames(1);
                let held = bytes(&rig);
                assert!(round < 2 || held == most, "{held} after {most}");
                most = most.max(held);
            }
        }
        // No more than two sizes on the way up.
        assert!(most <= 2 * chains(200 + 72, 236 + 72), "{most}");
    }

    /// The device refuses, with a panic here, whatever is out of its limits.
    #[test]
    fn a_target_of_any_size_can_be_painted() {
        for view in [vast as fn(&State) -> El, company, several, menu] {
            let Some(mut rig) = Rig::new(SIZE, 1.0, |s| s.view = view) else {
                return;
            };
            rig.stepper.update(|state, _| state.out = true);
            for (w, h, scale) in [
                (1_u16, 1_u16, 1.0_f32),
                (1, 300, 1.0),
                (8192, 40, 1.0),
                (40, 8192, 1.0),
                (420, 300, 0.25),
                (420, 300, 8.0),
                (3, 3, 1.0),
            ] {
                let size = (f32::from(w), f32::from(h));
                rig.stepper.resize(size, scale).unwrap();
                rig.frames(2);
                let (w, h) = rig.stepper.pixel_size();
                // Rounded up on both sides, and the sets of the last size and of this one.
                let whole = chains(u64::from(w) + 128, u64::from(h) + 128);
                rig.frames(260);
                let held = bytes(&rig);
                assert!(held <= 4 * whole, "{held} in {w} by {h}");
            }
        }
    }
}
