//! What a control does under a finger and on the way to where it was sent, frame by frame.
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "pixels and frames, all of them small and positive"
)]

use rune::{Color, Direction, El, Key, KeyEvent, Mods, TouchPhase};
use rusty_glass::components::{Ground, Slider, Switch};
use rusty_glass::material3::{Fill, Scheme, Seed};

use crate::history::{Bare, FRAME};
use crate::rig::{Dice, Picture, Rig, State};

fn scheme() -> Scheme {
    Seed::new(Color::srgb(0x0067_50a4)).scheme(false)
}

/// One control in the middle of a white page. An odd `page` lays it out from right to left.
fn alone(state: &State, control: impl FnOnce(&Ground<'_>) -> El) -> El {
    let scheme = scheme();
    let page = Fill {
        color: Color::WHITE,
        ink: scheme.on_surface,
    };
    let ground = Ground::solid(&scheme, &state.glass, page);
    rune::row()
        .w_full()
        .h_full()
        .center()
        .fill(Color::WHITE)
        .dir(if state.page % 2 == 1 {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .child(control(&ground))
}

fn slider(state: &State) -> El {
    alone(state, |ground| {
        let level = state.round as f32 / 100.0;
        let slider = Slider::new("slider", "Volume", level).width(160.0);
        let slider = if state.page > 1 {
            slider.vertical()
        } else {
            slider
        };
        slider
            .on_change(|state: &mut State, level, _| {
                state.round = (level * 100.0).round() as usize;
            })
            .on(ground)
    })
}

/// How long the stretches on a line are whose level is under `dark`, and the lighter ones between
/// them, in points.
fn stretches(levels: impl Iterator<Item = f32>, dark: f32, scale: f32) -> Vec<(bool, f32)> {
    let mut out: Vec<(bool, f32)> = vec![];
    for level in levels {
        let is_dark = level < dark;
        match out.last_mut() {
            Some((of, length)) if *of == is_dark => *length += 1.0 / scale,
            _ => out.push((is_dark, 1.0 / scale)),
        }
    }
    out
}

/// A key moves the handle and both parts of the track as one: the gap before the handle is as wide in
/// every frame as at rest.
#[test]
fn a_key_moves_a_slider_as_one() {
    for page in 0..3 {
        let Some(mut rig) = Rig::new((200.0, 200.0), 2.0, |s| {
            s.view = slider;
            s.page = page;
            s.round = 40;
        }) else {
            return;
        };
        // The gap between the accent and the first line of the ring, in the direction it goes.
        let gap = |picture: &Picture| {
            let middle = picture.width / 2;
            let along = 0..picture.width;
            let level = |at: usize| {
                let pixel = match page {
                    0 => picture.pixel(at, middle),
                    1 => picture.pixel(picture.width - 1 - at, middle),
                    _ => picture.pixel(middle, picture.height - 1 - at),
                };
                pixel.map(f32::from).iter().sum::<f32>() / 3.0
            };
            let parts = stretches(along.map(level), 160.0, picture.scale);
            // The page, the track, the gap.
            assert!(parts.len() > 3 && !parts[0].0, "{parts:?}");
            parts[2].1
        };
        let tab = |rig: &mut Rig, key| {
            rig.stepper.runtime_mut().key(KeyEvent {
                key,
                mods: Mods::default(),
            });
        };
        tab(&mut rig, Key::Tab);
        rig.frames(40);
        let rest = gap(&rig.picture());
        let mut ways = 0;
        for key in [
            Key::Right,
            Key::PageUp,
            Key::Home,
            Key::PageUp,
            Key::End,
            Key::PageDown,
        ] {
            let before = rig.picture();
            tab(&mut rig, key.clone());
            for frame in 0..24 {
                rig.frames(1);
                let picture = rig.picture();
                if rig.stepper.state().round == 0 {
                    // There is nothing before the handle.
                    continue;
                }
                let now = gap(&picture);
                assert!(
                    (now - rest).abs() <= 1.0,
                    "page {page}, {key:?}, frame {frame}: {now} and not {rest}"
                );
                ways += usize::from(picture != before);
            }
        }
        assert!(ways > 20, "it did not move");
    }
}

fn switch(state: &State) -> El {
    alone(state, |ground| {
        Switch::new("switch", "Grid", state.out)
            .on_press(|state: &mut State| {
                state.out = !state.out;
                state.log.push("turned".into());
            })
            .on(ground)
    })
}

/// A press turns a switch over, by hand and by key. A hand that goes along with the handle turns it
/// over only where it lets go on the other side, or throws it there. Never twice, and what was done
/// to it before does not matter.
#[test]
fn a_switch_goes_where_a_hand_takes_it() {
    let mut dice = Dice::new(7);
    let mut turned = [0; 2];
    let mut rigs = [false, true].map(|backward| {
        Bare::sized(
            (120.0, 60.0),
            State {
                view: switch,
                page: usize::from(backward),
                ..State::default()
            },
            |state, _| (state.view)(state),
            |state| &state.glass,
        )
    });
    let mut clock = 0.0;
    for round in 0..900 {
        let backward = dice.next() < 0.5;
        let rig = &mut rigs[usize::from(backward)];
        rig.rest();
        clock += 10.0;
        let on = rig.runtime.state.out;
        rig.runtime.state.log.clear();
        let (x, y) = rig.runtime.find("switch").unwrap();
        if dice.next() < 0.1 {
            rig.key(Key::Tab);
            rig.key(Key::Enter);
            rig.rest();
            assert_eq!(rig.runtime.state.log.len(), 1, "round {round}, a key");
            continue;
        }
        let finger = dice.next() < 0.5;
        let hand = |rig: &mut Bare<State>, phase, x, y, clock: f64| match phase {
            _ if finger => rig.runtime.touch(1, phase, x, y, clock),
            TouchPhase::Started => {
                rig.runtime.pointer_move(x, y);
                rig.runtime.pointer_down(x, y);
            }
            TouchPhase::Moved => rig.runtime.pointer_move(x, y),
            _ => rig.runtime.pointer_up(x, y),
        };
        // Points toward the side where it is on, and across.
        let toward = if backward { -1.0 } else { 1.0 };
        let way = (dice.next() - 0.5) * 60.0;
        let across = if dice.next() < 0.3 { 12.0 } else { 0.0 };
        hand(rig, TouchPhase::Started, x, y, clock);
        rig.frame(FRAME);
        let steps = 1 + (dice.next() * 4.0) as u16;
        for step in 1..=steps {
            clock += FRAME;
            let part = f32::from(step) / f32::from(steps);
            let (x, y) = (x + toward * way * part, y + across * part);
            hand(rig, TouchPhase::Moved, x, y, clock);
            rig.frame(FRAME);
        }
        let thrown = dice.next() < 0.3;
        if !thrown {
            for _ in 0..20 {
                rig.frame(FRAME);
            }
            clock += 20.0 * FRAME;
        }
        assert!(rig.runtime.state.log.is_empty(), "before it was let go");
        let gives_up = dice.next() < 0.1;
        if gives_up {
            rig.key(Key::Escape);
        }
        clock += FRAME;
        let (to_x, to_y) = (x + toward * way, y + across);
        hand(rig, TouchPhase::Ended, to_x, to_y, clock);
        rig.rest();
        let count = rig.runtime.state.log.len();
        // At an edge, or at the speed of a throw, either is right. A finger that sets out across may
        // move the page, and has a wider way to go until it drags.
        let near = |edge: f32| (way.abs() - edge).abs() < 0.1;
        let slow = thrown && way.abs() / f32::from(steps) < 5.0;
        let page = finger && (way.abs() < 8.5 || across > 0.0);
        let case = format!(
            "round {round}: finger {finger}, on {on}, backward {backward}, {way} and {across} in \
             {steps}, thrown {thrown}, given up {gives_up}"
        );
        assert_eq!(count, usize::from(rig.runtime.state.out != on), "{case}");
        if near(4.0) || near(10.0) || slow || page {
            continue;
        }
        let wants = if gives_up {
            on
        } else if way.abs() < 4.0 {
            !on
        } else if thrown {
            way > 0.0
        } else if on {
            way > -10.0
        } else {
            way > 10.0
        };
        assert_eq!(rig.runtime.state.out, wants, "{case}");
        turned[usize::from(wants != on)] += 1;
    }
    assert!(turned.iter().all(|times| *times > 80), "{turned:?}");
}

/// The middle of the handle along the window, in points, on a switch that is off.
fn handle(picture: &Picture) -> f32 {
    let row = picture.height / 2;
    let dark = |x: usize| picture.pixel(x, row)[1] < 100;
    let (mut best, mut start) = ((0, 0), None);
    for x in 0..=picture.width {
        match (x < picture.width && dark(x), start) {
            (true, None) => start = Some(x),
            (false, Some(from)) => {
                if x - from > best.1 - best.0 {
                    best = (from, x);
                }
                start = None;
            }
            _ => {}
        }
    }
    (best.0 + best.1) as f32 * 0.5 / picture.scale
}

/// From the first move on the handle is as far from the finger as when it was taken, in the next
/// frame.
#[test]
fn a_handle_stays_under_the_finger() {
    for backward in [false, true] {
        let Some(mut rig) = Rig::new((120.0, 60.0), 4.0, |s| {
            s.view = switch;
            s.page = usize::from(backward);
        }) else {
            return;
        };
        let (x, y) = rig.place("switch");
        let toward = if backward { -1.0 } else { 1.0 };
        rig.press("switch");
        rig.frames(20);
        let taken = handle(&rig.picture());
        for way in [1.0, 3.0, 8.0, 15.0, 19.0, 12.0, 6.0, 2.0] {
            rig.stepper.runtime_mut().pointer_move(x + toward * way, y);
            rig.frames(1);
            let now = (handle(&rig.picture()) - taken) * toward;
            assert!((now - way).abs() < 0.3, "{backward}: {now} for {way}");
        }
    }
}

/// Whatever is done with a switch, nothing of it is drawn outside its track, and its handle does not
/// change its colour from one frame to the next.
#[test]
fn a_handle_keeps_to_its_track_and_its_colour() {
    let Some(mut rig) = Rig::new((120.0, 60.0), 2.0, |s| s.view = switch) else {
        return;
    };
    let (x, y) = rig.place("switch");
    let outside = |picture: &Picture| {
        let round = 16.0;
        for py in 0..picture.height {
            for px in 0..picture.width {
                let (ox, oy) = (
                    (px as f32 + 0.5) / picture.scale - x,
                    (py as f32 + 0.5) / picture.scale - y,
                );
                let far = (ox.abs() - 10.0).max(0.0).hypot(oy) - round;
                if far > 0.75 && picture.pixel(px, py) != [255; 3] {
                    return Some((ox, oy));
                }
            }
        }
        None
    };
    // Tap, drag to the end and let go with speed, and tap again on the way.
    for (ways, pause) in [
        (&[0.0][..], 30),
        (&[-10.0, -20.0, -30.0], 30),
        (&[10.0, 20.0, 40.0], 30),
        (&[0.0], 3),
        (&[0.0], 5),
        (&[0.0], 30),
        (&[6.0, 14.0], 30),
        (&[-6.0, -14.0], 30),
        (&[6.0, 14.0], 30),
        (&[-6.0, -14.0], 30),
    ] {
        rig.press("switch");
        rig.frames(4);
        for way in ways {
            rig.stepper.runtime_mut().pointer_move(x + way, y);
            rig.frames(1);
        }
        let before = rig.picture();
        rig.stepper
            .runtime_mut()
            .pointer_up(x + ways[ways.len() - 1], y);
        for frame in 0..pause {
            rig.frames(1);
            let picture = rig.picture();
            let out = outside(&picture);
            assert!(out.is_none(), "{ways:?}, frame {frame}: drawn at {out:?}");
            if frame == 0 {
                let places = [x - 10.0, x + 10.0];
                let most = places.map(|x| (before.level(x, y) - picture.level(x, y)).abs());
                assert!(most.iter().all(|by| *by < 60.0), "{ways:?}: {most:?}");
            }
        }
    }
}
