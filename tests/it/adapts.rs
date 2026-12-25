//! Glass that turns light and dark with the page behind it.

use rune::{Color, El};
use rusty_glass::{Env, Glass};

use crate::rig::{Rig, State, contrast, grey};

const LIGHT: f32 = 0.97;
const DARK: f32 = 0.12;

/// A page of one grey under a bar whose own glass is dark.
fn bar(state: &State) -> El {
    let page = [grey(1.0), grey(0.0), grey(0.46)][state.page];
    let mut group = state.glass.group("bar");
    let glass = Glass::regular(grey(DARK), grey(0.95));
    let mut piece = group.piece("bar", glass).size(200.0, 56.0).pill();
    if state.out {
        piece = piece.adapts(Glass::regular(grey(LIGHT), grey(0.08)));
    }
    let bar = piece.el();
    rune::el().w_full().h_full().fill(page).child(
        rune::el()
            .absolute(20.0, 20.0)
            .child(group.el(rune::el().child(bar))),
    )
}

fn rig(page: usize) -> Option<Rig> {
    Rig::new((240.0, 100.0), 1.0, |s| {
        s.view = bar;
        s.out = true;
        s.page = page;
        s.env = Some(Env::default());
    })
}

fn ink(rig: &Rig) -> Color {
    let ink = rig.stepper.runtime().state.glass.group("bar").ink("bar");
    ink.unwrap().get()
}

fn dark(c: Color) -> bool {
    c.g < 0.18
}

fn show(rig: &mut Rig, page: usize) {
    rig.stepper.update(|s, _| s.page = page);
}

/// Steps until nothing moves, and counts the frames. The headless runner does not wait for the card
/// as a display does, so each frame is read.
fn settle(rig: &mut Rig) -> usize {
    for count in 0..200 {
        rig.frames(1);
        rig.collect();
        if !rig.moving() {
            return count;
        }
    }
    panic!("it never comes to rest");
}

#[test]
fn it_turns_with_the_page_and_rests() {
    let Some(mut rig) = rig(0) else { return };
    settle(&mut rig);
    assert!(dark(ink(&rig)), "light glass over white");
    for (page, wanted) in [(1, false), (0, true), (1, false)] {
        show(&mut rig, page);
        let frames = settle(&mut rig);
        assert_eq!(dark(ink(&rig)), wanted, "on page {page}");
        assert!(frames < 60, "{frames} frames");
        // A frame that something else asked for is followed by one more, and then by none.
        rig.frames(1);
        rig.collect();
        assert!(settle(&mut rig) <= 1);
    }
}

/// The page changes in every frame after the first change in turn, also in the one in which the last
/// answer comes, after which no other would be drawn.
#[test]
fn a_change_in_the_last_frame_is_not_missed() {
    for later in 0..5 {
        let Some(mut rig) = rig(1) else { return };
        settle(&mut rig);
        rig.stepper.update(|s, _| s.round += 1);
        for _ in 0..=later {
            rig.frames(1);
            rig.collect();
        }
        show(&mut rig, 0);
        settle(&mut rig);
        assert!(dark(ink(&rig)), "it missed a change {later} frames later");
    }
}

#[test]
fn what_stands_on_it_can_be_read_while_it_turns() {
    let Some(mut rig) = rig(0) else { return };
    settle(&mut rig);
    for page in [1, 0] {
        show(&mut rig, page);
        let mut turned = false;
        let before = dark(ink(&rig));
        for frame in 0..60 {
            // The ink is written for the next frame, which shows it with the glass of then.
            let ink = ink(&rig);
            rig.frames(1);
            let ground = rig.picture().colour(120.0, 48.0);
            let found = contrast(ink, ground);
            assert!(found > 4.4, "{found} in frame {frame} on page {page}");
            turned |= dark(ink) != before;
        }
        assert!(turned, "it did not turn on page {page}");
    }
}

/// Black and white are read equally well on this grey. Whatever it wears it keeps.
#[test]
fn near_the_middle_it_stays_as_it_is() {
    for page in [0, 1] {
        let Some(mut rig) = rig(page) else { return };
        settle(&mut rig);
        let before = dark(ink(&rig));
        show(&mut rig, 2);
        settle(&mut rig);
        assert_eq!(dark(ink(&rig)), before, "from page {page}");
    }
}

#[test]
fn a_page_that_flashes_turns_it_twice_in_a_second_at_most() {
    let Some(mut rig) = rig(0) else { return };
    settle(&mut rig);
    let mut turns = 0;
    let mut last = dark(ink(&rig));
    for frame in 0..120_usize {
        show(&mut rig, frame / 6 % 2);
        rig.frames(1);
        rig.collect();
        let now = dark(ink(&rig));
        turns += usize::from(now != last);
        last = now;
    }
    assert!((1..=5).contains(&turns), "{turns} turns in two seconds");
}

#[test]
fn glass_that_does_not_adapt_asks_for_nothing() {
    let Some(mut rig) = rig(0) else { return };
    rig.stepper.update(|s, _| s.out = false);
    settle(&mut rig);
    assert!(!dark(ink(&rig)), "it has its own glass again");
    show(&mut rig, 1);
    rig.frames(1);
    assert!(!rig.moving(), "it waits for something");
}
