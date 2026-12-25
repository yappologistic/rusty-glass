//! What the painter keeps between frames must not be seen: textures, uniforms and bind groups
//! under any number of groups, sizes and scales, and after the device lost it all.

use rune::{CacheTrim, Color, El};

use crate::history::below;
use crate::rig::{Dice, Rig, State};

/// `page` groups of many sizes over stripes, so that more of them are there than textures are kept.
fn many(state: &State) -> El {
    let stripe = |index: u8| {
        let at = f32::from(index) * 12.0;
        let stripe = rune::el().absolute(at, 0.0).size(6.0, 2000.0);
        stripe.fill([Color::BLACK, Color::srgb(0x00c0_3020)][usize::from(index % 2)])
    };
    let mut page = rune::el().w_full().h_full().fill(Color::WHITE);
    page = page.children((0..60).map(stripe));
    let sizes = [40.0_f32, 200.0, 64.0, 120.0, 30.0, 260.0, 90.0];
    for index in 0..state.page {
        let (wide, high) = (sizes[index % 7], sizes[(index * 3 + 1) % 7]);
        let mut group = state.glass.group(&format!("group {index}"));
        let first = group.piece("first", state.quiet).size(wide, high);
        let first = first.radius(16.0).el();
        let second = group.piece("second", state.quiet).size(48.0, 48.0);
        let second = second.pill().behind("first").shown(state.out).el();
        let both = rune::row().gap(8.0).child(first).child(second);
        #[expect(clippy::cast_precision_loss, reason = "a handful of groups")]
        let at = index as f32 * 31.0;
        page = page.child(group.el(both).absolute(at, at * 0.7));
    }
    page
}

mod screens {
    use super::*;

    const SIZE: (f32, f32) = (420.0, 300.0);

    #[test]
    fn the_past_of_the_painter_does_not_show() {
        let Some(mut rig) = Rig::new(SIZE, 1.0, |state| state.view = many) else {
            return;
        };
        let mut dice = Dice::new(11);
        for round in 0..ROUNDS {
            for _ in 0..6 {
                let (count, out) = (below(&mut dice, 9), dice.next() < 0.5);
                match below(&mut dice, 6) {
                    0 | 1 => rig.stepper.update(|state, _| state.page = count),
                    2 => rig.stepper.update(|state, _| state.out = out),
                    3 => {
                        let size = [SIZE, (90.0, 700.0), (900.0, 60.0), (2.0, 2.0)];
                        let scale = [1.0, 1.25, 2.0][below(&mut dice, 3)];
                        let size = size[below(&mut dice, 4)];
                        rig.stepper.resize(size, scale).unwrap();
                    }
                    4 => {
                        let trim = CacheTrim::Rest { all: out };
                        rig.pass.borrow_mut().trim_caches(trim);
                    }
                    _ => rig.pass.borrow_mut().release_gpu(),
                }
                rig.frames(below(&mut dice, 4));
            }
            let scale = [1.0, 1.5][round % 2];
            rig.stepper.resize(SIZE, scale).unwrap();
            rig.settle();
            rig.frames(2);
            let (page, out) = (rig.stepper.state().page, rig.stepper.state().out);
            let mut fresh = Rig::new(SIZE, scale, |state| {
                (state.view, state.page, state.out) = (many, page, out);
            })
            .unwrap();
            fresh.settle();
            fresh.frames(2);
            let old = rig.stepper.read_rgba_buffer().unwrap();
            let new = fresh.stepper.read_rgba_buffer().unwrap();
            assert_eq!((old.width, old.height), (new.width, new.height));
            let off = old.bytes.iter().zip(&new.bytes);
            let off = off.map(|(a, b)| a.abs_diff(*b)).max();
            assert!(off < Some(3), "{off:?} in round {round} with {page} groups");
        }
    }
}

const ROUNDS: usize = 12;
