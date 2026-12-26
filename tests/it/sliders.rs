//! Sliders that take the room there is.

use rune::{Color, Cx, Direction, El};
use rusty_glass::components::{Ground, Slider};
use rusty_glass::material3::{Fill, Seed};
use rusty_glass::{Env, Stage};

use crate::history::{Bare, FRAME};
use crate::rig::Dice;

const WINDOW: f32 = 1200.0;
/// The slider's own numbers: half of the handle, the gap beside it, and half of the track.
const HANDLE: f32 = 2.0;
const GAP: f32 = 6.0;
const ROUND: f32 = 8.0;

#[derive(Clone, Debug, Default)]
struct App {
    glass: Stage,
    room: f32,
    /// How much of it something in the same line takes. Without one it is alone in a column.
    beside: Option<f32>,
    step: Option<f32>,
    value: f32,
    stands: bool,
    backward: bool,
    /// It has a length of its own and does not fill its parent.
    width: Option<f32>,
}

fn view(app: &App, cx: &mut Cx<App>) -> El {
    app.glass.set_env(Env::of(cx, Color::BLACK));
    let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(false);
    let page = Fill {
        color: scheme.surface,
        ink: scheme.on_surface,
    };
    let ground = Ground::solid(&scheme, &app.glass, page);
    let mut slider = Slider::new("slider", "Level", app.value)
        .on_change(|app: &mut App, value, _| app.value = value);
    slider = match app.width {
        Some(width) => slider.width(width),
        None => slider.fills(),
    };
    if let Some(step) = app.step {
        slider = slider.step(step);
    }
    if app.stands {
        slider = slider.vertical();
    }
    let slider = match (app.width, app.stands) {
        (Some(_), false) => slider.on(&ground).min_w(0.0).shrink(),
        (Some(_), true) => slider.on(&ground).min_h(0.0).shrink(),
        (None, _) => slider.on(&ground),
    };
    let other = |long: f32| {
        let other = rune::el().shrink_by(0.0);
        if app.stands {
            other.size(20.0, long)
        } else {
            other.size(long, 20.0)
        }
    };
    let content = match (app.beside, app.stands) {
        (Some(long), false) => rune::row().child(slider).child(other(long)),
        (Some(long), true) => rune::col().child(slider).child(other(long)),
        (None, false) => rune::col().child(slider),
        (None, true) => rune::row().child(slider),
    };
    let content = if app.stands {
        content.size(300.0, app.room)
    } else {
        content.size(app.room, 300.0)
    };
    let direction = if app.backward {
        Direction::Rtl
    } else {
        Direction::Ltr
    };
    rune::el()
        .w_full()
        .h_full()
        .child(content.absolute(0.0, 0.0).dir(direction))
}

fn window(app: App) -> Bare<App> {
    let mut rig = Bare::sized((WINDOW, WINDOW), app, view, |app| &app.glass);
    // The first frame may be the only one, as in a picture of the window.
    rig.frame(FRAME);
    rig
}

fn place(rig: &Bare<App>) -> [f32; 4] {
    let all = rig.runtime.elements();
    let slider = all.iter().find(|el| el.role == "slider");
    slider.unwrap().rect
}

/// How far from the least value the middles of the dots are that can be seen, in order.
fn dots(rig: &Bare<App>) -> Vec<f32> {
    let app = &rig.runtime.state;
    let [x, y, w, h] = place(rig);
    let mut dots: Vec<f32> = (rig.runtime.elements().iter())
        .filter(|el| (el.rect[2] - 4.0).abs() < 0.01 && (el.rect[3] - 4.0).abs() < 0.01)
        .filter(|el| el.visible[2] > 2.0 && el.visible[3] > 2.0)
        .map(|el| {
            let [across, down] = [el.rect[0] + 2.0 - x, el.rect[1] + 2.0 - y];
            // In the middle of the track.
            let (off, along) = match (app.stands, app.backward) {
                (true, _) => (across - w * 0.5, h - down),
                (false, true) => (down - h * 0.5, w - across),
                (false, false) => (down - h * 0.5, across),
            };
            assert!(off.abs() < 0.6, "{off}");
            along
        })
        .collect();
    dots.sort_by(f32::total_cmp);
    dots
}

/// It is as long as the room, a press anywhere on it gives the value of that place, and each step
/// has its tick there, unless they would stand too near to each other.
#[test]
fn a_slider_fills_its_parent() {
    let mut dice = Dice::new(7);
    let [mut ticked, mut plain] = [0; 2];
    for round in 0..160 {
        let step = [None, Some(0.5), Some(0.2), Some(0.05), Some(0.01)][round % 5];
        let app = App {
            room: 50.0 + 1100.0 * dice.next() * dice.next(),
            beside: (dice.next() < 0.5).then(|| 60.0 * dice.next()),
            step,
            value: dice.next(),
            stands: dice.next() < 0.3,
            backward: dice.next() < 0.5,
            ..App::default()
        };
        let room = app.room - app.beside.unwrap_or(0.0);
        let mut tell = format!("{app:?}");
        tell.replace_range(..tell.find("room").unwrap(), "");
        let (stands, backward) = (app.stands, app.backward);
        let mut rig = window(app);
        for again in 0..2 {
            let [x, y, w, h] = place(&rig);
            let (long, across) = if stands { (h, w) } else { (w, h) };
            assert!((long - room.max(48.0)).abs() < 0.6, "{tell}: {long}");
            assert!((across - 48.0).abs() < 0.1, "{tell}: {across}");
            let value = rig.runtime.state.value;
            let stop = step.map_or(value, |step| (value / step).round() * step);
            let handle = HANDLE + stop.min(1.0) * (long - 2.0 * HANDLE);
            let every = step.filter(|step| step * (long - 2.0 * ROUND) >= 12.0);
            let mut wanted = Vec::new();
            for count in 0..=100_u8 {
                let share = every.map_or(0.0, |step| f32::from(count) * step);
                if share < 1.0 - 1e-3 && (count == 0 || share > 0.0) && every.is_some() {
                    wanted.push(ROUND + share * (long - 2.0 * ROUND));
                }
            }
            wanted.push(long - ROUND);
            // Under the handle and in the gaps beside it is no track to stand on.
            let clear = |at: &f32| (at - handle).abs() > HANDLE + GAP + 2.0;
            let seen = dots(&rig);
            for at in wanted.iter().filter(|at| clear(at)) {
                let twice = seen.iter().filter(|dot| (*dot - at).abs() < 0.6).count();
                assert_eq!(twice, 1, "{tell}: {at} of {long} in {seen:?}");
            }
            for dot in seen.iter().filter(|dot| clear(dot)) {
                let known = wanted.iter().any(|at| (dot - at).abs() < 0.6);
                assert!(known, "{tell}: {dot} of {long}, {wanted:?}");
            }
            ticked += usize::from(every.is_some());
            plain += usize::from(step.is_some() && every.is_none());
            // Beside the handle, which moves nothing until it is dragged.
            let share = if again == 0 { 0.93 } else { 0.07 };
            let share = if (share - stop).abs() * long < 14.0 {
                1.0 - share
            } else {
                share
            };
            let along = HANDLE + share * (long - 2.0 * HANDLE);
            let [px, py] = match (stands, backward) {
                (true, _) => [x + w * 0.5, y + h - along],
                (false, true) => [x + w - along, y + h * 0.5],
                (false, false) => [x + along, y + h * 0.5],
            };
            rig.runtime.pointer_move(px, py);
            rig.runtime.pointer_down(px, py);
            rig.runtime.pointer_up(px, py);
            rig.rest();
            let wanted = step.map_or(share, |step| (share / step).round() * step);
            let value = rig.runtime.state.value;
            if (share - stop).abs() * long > 14.0 {
                assert!((value - wanted).abs() < 0.02, "{tell}: {value}, {wanted}");
            }
        }
    }
    assert!(ticked > 40 && plain > 40, "{ticked}, {plain}");
}

/// Also one with a length of its own that the app gave less room: its ticks are where its steps are.
#[test]
fn a_slider_without_enough_room_keeps_its_ticks_on_its_steps() {
    for backward in [false, true] {
        for stands in [false, true] {
            for (room, count) in [(90.0, 5), (130.0, 5), (60.0, 1), (400.0, 5)] {
                let app = App {
                    room,
                    beside: Some(10.0),
                    step: Some(0.25),
                    value: 1.0,
                    stands,
                    backward,
                    width: Some(300.0),
                    ..App::default()
                };
                let rig = window(app);
                let [_, _, w, h] = place(&rig);
                let long = if stands { h } else { w };
                assert!((long - (room - 10.0).min(300.0)).abs() < 0.6, "{long}");
                let seen = dots(&rig);
                // The last is under the handle at the end.
                assert!(seen.len() + 1 >= count, "{room}: {seen:?}");
                for (index, dot) in seen.iter().enumerate().take(count - 1) {
                    #[expect(clippy::cast_precision_loss, reason = "a handful")]
                    let at = ROUND + index as f32 * 0.25 * (long - 2.0 * ROUND);
                    assert!((dot - at).abs() < 0.6, "{room}: {dot}, {at}");
                }
            }
        }
    }
}

#[test]
fn a_slider_in_no_room_at_all_still_paints_and_answers() {
    for room in [0.0, 1.0, f32::NAN, f32::INFINITY, -40.0, 1e9] {
        for step in [None, Some(0.1), Some(1e-9), Some(f32::NAN)] {
            for value in [0.0, 1e-9, 0.5, 1.0, f32::NAN] {
                let mut rig = window(App {
                    room,
                    step,
                    value,
                    ..App::default()
                });
                rig.runtime.pointer_move(20.0, 24.0);
                rig.runtime.pointer_down(20.0, 24.0);
                rig.runtime.pointer_move(40.0, 24.0);
                rig.runtime.pointer_up(40.0, 24.0);
                rig.rest();
                let elements = rig.runtime.elements().len();
                assert!(elements < 500, "{room}, {step:?}: {elements}");
            }
        }
    }
}
