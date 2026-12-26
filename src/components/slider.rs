//! A value between two others.

use std::fmt;
use std::rc::Rc;

use rune::{Color, Direction, Drag, El, Orientation, Phase, Tx};

use super::{Ground, RING, TARGET};
use crate::material3::{MotionScheme, state};
use crate::piece::length;

/// `SliderTokens.kt`: the track, the handle, the room between the two, and the dot at the end.
const TRACK: f32 = 16.0;
const HANDLE: [f32; 2] = [4.0, 44.0];
const HELD: f32 = 2.0;
const GAP: f32 = 6.0;
const STOP: f32 = 4.0;
/// `Slider.kt`, `TrackInsideCornerSize`.
const INSIDE: f32 = 2.0;
/// `Slider.kt`, `drawTrack`: ticks stand between the middles of the two round ends. Nearer to each
/// other than this they would be a dotted line, and are left out.
const TICKS: f32 = 3.0 * STOP;

/// Gives the element its handlers. They know the state of the app, and the slider does not.
type Wire = Box<dyn FnOnce(El, Scale, f32, bool) -> El>;

/// The values a slider goes through.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale {
    low: f32,
    high: f32,
    step: Option<f32>,
}

impl Scale {
    /// The same with ends that are numbers and in order, and a step that leads somewhere.
    fn sound(self) -> Self {
        let number = |v: f32, other| if v.is_finite() { v } else { other };
        let low = number(self.low, 0.0);
        Self {
            low,
            high: number(self.high, low).max(low),
            step: self.step.filter(|step| *step > 0.0 && step.is_finite()),
        }
    }

    /// `value` within the ends, on a step if there are any, and never no number at all.
    fn fit(self, value: f32) -> f32 {
        let (low, high) = (self.low, self.high);
        let value = if value.is_nan() { low } else { value };
        let value = value.max(low).min(high);
        let Some(step) = self.step else {
            return value;
        };
        // The last step that is no further than the end. Three tenths are three steps of a tenth,
        // although the division gives a hair less.
        let last = ((high - low) / step * 1.000_01).floor();
        let stop = low + ((value - low) / step).round().min(last) * step;
        // Steps too small to count are none.
        if stop.is_finite() {
            stop.min(high)
        } else {
            value
        }
    }

    fn share(self, value: f32) -> f32 {
        let room = self.high - self.low;
        if room > 0.0 {
            ((self.fit(value) - self.low) / room).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The value for a pointer `along` points from the beginning of a slider that is `width` long.
    fn at(self, along: f32, width: f32) -> f32 {
        let [handle, _] = HANDLE;
        let room = (width - handle).max(1.0);
        let share = ((along - handle * 0.5) / room).clamp(0.0, 1.0);
        self.fit(self.low + (self.high - self.low) * share)
    }

    /// What one press of an arrow key adds: a step, or a hundredth of the way (`Slider.kt`).
    fn nudge(self) -> f32 {
        self.step.unwrap_or((self.high - self.low) * 0.01)
    }

    /// Where the ticks of a track that is `width` long have their middles: at every step but the
    /// last value, which has the dot. None where they would be too near to each other.
    fn ticks(self, width: f32) -> impl Iterator<Item = f32> {
        let (room, along) = (self.high - self.low, width - TRACK);
        let step = self.step.unwrap_or(0.0) / room;
        let apart = step * along;
        let every = (room > 0.0 && apart >= TICKS && apart.is_finite()).then_some(step);
        every.into_iter().flat_map(move |step| {
            (0..=u16::MAX)
                .map(move |count| f32::from(count) * step)
                .take_while(|share| *share < 1.0 - 1e-3)
                .map(move |share| TRACK * 0.5 + share * along)
        })
    }
}

/// A slider that lies on glass, in Material's expressive form (`SliderTokens.kt`): a thick track
/// that parts around an upright handle, a dot where the value stops, and a handle that is half as
/// wide while it is held or has the keyboard.
///
/// With a [`step`](Self::step) it has a tick for each, unless they would stand nearer than 12
/// points.
///
/// It lies, or stands with its least value at the foot if it is [`vertical`](Self::vertical) or on a
/// [`Toolbar`](super::Toolbar) that is.
///
/// The part of the track before the handle is opaque and has the scheme's accent, moved toward the
/// ink of the glass where it could not be seen over everything. The rest lets the glass through.
///
/// The focus ring is around the handle, which is what the keys move. Next to the round end of a bar
/// the slider wants 8 points of room beside it, or above and below if it stands: without them the
/// handle touches the edge of the glass at the ends.
///
/// The arrow keys move it by a [`step`](Self::step), Page Up and Page Down by ten, Home and End to
/// its ends. A press beside the handle takes it there, and a press on it moves nothing yet.
///
/// See the example at [`Ground`].
pub struct Slider {
    key: String,
    label: String,
    value: f32,
    scale: Scale,
    width: f32,
    vertical: bool,
    spoken: Option<String>,
    disabled: bool,
    wire: Option<Wire>,
}

impl fmt::Debug for Slider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Slider")
            .field("key", &self.key)
            .field("value", &self.value)
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

impl Slider {
    /// A slider named `label` that stands at `value`, between 0 and 1.
    pub fn new(key: &str, label: impl Into<String>, value: f32) -> Self {
        Self {
            key: key.to_owned(),
            label: label.into(),
            value,
            scale: Scale {
                low: 0.0,
                high: 1.0,
                step: None,
            },
            width: 200.0,
            vertical: false,
            spoken: None,
            disabled: false,
            wire: None,
        }
    }

    /// The least and the greatest value.
    #[must_use]
    pub fn range(mut self, low: f32, high: f32) -> Self {
        self.scale.low = low;
        self.scale.high = high;
        self
    }

    /// It stops at every `step` from the least value on. Where they do not go into the range evenly,
    /// the last one is the end.
    #[must_use]
    pub fn step(mut self, step: f32) -> Self {
        self.scale.step = Some(step);
        self
    }

    /// How long it is, in points: 200 without this. One that stands is as high.
    #[must_use]
    pub fn width(mut self, points: f32) -> Self {
        self.width = length(points);
        self
    }

    /// It stands, and up is more, as with the arrow keys.
    #[must_use]
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// What a screen reader says for the value, such as "2 minutes 10". Without this it says the
    /// number.
    #[must_use]
    pub fn spoken(mut self, words: impl Into<String>) -> Self {
        self.spoken = Some(words.into());
        self
    }

    /// Greys it out and stops it from answering.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The value was moved. The last argument is false while a pointer still holds the handle, for
    /// work that should wait until it lets go. A drag that is taken back, with Escape, moves the
    /// value back to where it was.
    #[must_use]
    pub fn on_change<S: 'static>(mut self, change: impl Fn(&mut S, f32, bool) + 'static) -> Self {
        self.wire = Some(Box::new(move |el, scale, value, stands| {
            wire(el, scale, value, stands, &Rc::new(change))
        }));
        self
    }

    /// The slider on its ground.
    #[must_use = "an element is there only where the view lays it out"]
    pub fn on(mut self, ground: &Ground<'_>) -> El {
        self.scale = self.scale.sound();
        let [handle, height] = HANDLE;
        let stands = self.vertical || ground.stands();
        // Everything is laid out from the least value to the greatest, and across that way.
        let sized = |el: El, along: f32, across: f32| {
            if stands {
                el.size(across, along)
            } else {
                el.size(along, across)
            }
        };
        let pinned = |el: El, low: Option<f32>, high: Option<f32>, across: f32| {
            if stands {
                el.pin(Some(across), high, None, low)
            } else {
                el.pin(low, Some(across), high, None)
            }
        };
        let rounded = |el: El, low: f32, high: f32| {
            el.corners(if stands {
                [high, high, low, low]
            } else {
                [low, high, high, low]
            })
        };
        let share = self.scale.share(self.value);
        // `DisabledActiveTrackColor`: one that cannot be used has no colour.
        let accent = if self.disabled {
            ground.line()
        } else {
            ground.accent(ground.scheme().primary)
        };
        let (round, low_edge) = (TRACK * 0.5, (TRACK - STOP) * 0.5);
        let ticks: Vec<f32> = self.scale.ticks(self.width).collect();
        let dot = |color: Color| {
            rune::el()
                .size(STOP, STOP)
                .radius(STOP * 0.5)
                .fill(color)
                .a11y_hidden()
        };
        // All that moves with a new value does so on one spring, or a key would send the handle over
        // the track ahead of it.
        let together = MotionScheme::EXPRESSIVE.fast_effects;
        let track = |share: f32, part: El| {
            let room = rune::row().flex_basis(0.0).grow(share).motion(together);
            if stands {
                let part = part.w(TRACK).clip_y().a11y_hidden();
                room.min_h(0.0).w(TRACK).clip_y().child(part)
            } else {
                let part = part.h(TRACK).clip_x().a11y_hidden();
                room.min_w(0.0).h(TRACK).clip_x().child(part)
            }
        };
        // Each part of the track keeps the gap from the handle, and is gone where there is no room
        // for more than that.
        let before = pinned(rune::el(), Some(0.0), Some(GAP), 0.0)
            .fill(accent)
            .children(ticks.iter().map(|middle| {
                let tick = dot(Ground::over(accent, ground.scheme().on_primary));
                pinned(tick, Some(middle - STOP * 0.5), None, low_edge)
            }));
        // `SliderTokens` has the dot 4 from the end, and `drawTrack` of `Slider.kt` does not use that:
        // its middle is that of the round end, as here.
        let from_end = |middle: f32| {
            let away = self.width - middle - STOP * 0.5;
            pinned(dot(ground.line()), None, Some(away), low_edge)
        };
        let after = pinned(rune::el(), Some(GAP), Some(0.0), 0.0)
            .fill(ground.track())
            .children(ticks.iter().copied().map(from_end))
            .child(from_end(self.width - round));
        // Its sides are a border, which goes while it has the keyboard, and reaches under the
        // middle so that no line shows between the two.
        let side = (handle - HELD) * 0.5;
        let rib = if stands {
            rune::el().absolute(0.0, side)
        } else {
            rune::el().absolute(side, 0.0)
        };
        let grip = sized(rune::row(), handle, height)
            .shrink_by(0.0)
            .center()
            .radius(handle * 0.5)
            .border(side + 0.5, accent)
            .focus_border(Color::TRANSPARENT)
            .focus_ring(RING[0], RING[0], ground.line())
            .motion(together)
            .child(sized(rib, HELD, height).radius(HELD * 0.5).fill(accent));
        let (low, high) = (self.scale.low, self.scale.high);
        let narrow = HELD / handle;
        let grip = ground.squeezed(grip, if stands { [1.0, narrow] } else { [narrow, 1.0] });
        let before = track(share, rounded(before, round, INSIDE));
        let after = track(1.0 - share, rounded(after, INSIDE, round));
        let line = if stands {
            rune::col().child(after).child(grip).child(before)
        } else {
            rune::row().child(before).child(grip).child(after)
        };
        let mut line = sized(line, self.width, TARGET).items_center();
        if self.disabled {
            line = line.layer_opacity(state::DISABLED);
        }
        let mut slider = sized(rune::row(), self.width, TARGET)
            .key(&*self.key)
            .role("slider")
            .orientation(if stands {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            })
            .label(self.label)
            .range_value(
                f64::from(self.scale.fit(self.value)),
                f64::from(low),
                f64::from(high),
            )
            .range_step(f64::from(self.scale.nudge()))
            .disabled(self.disabled)
            .focusable(true)
            .radius(round)
            .no_focus_ring()
            .press_group()
            .child(ground.paced(line));
        if let Some(words) = self.spoken {
            slider = slider.a11y_value(words);
        }
        match self.wire {
            Some(wire) if !self.disabled => wire(slider, self.scale, self.value, stands),
            _ => slider,
        }
    }
}

fn wire<S: 'static, F: Fn(&mut S, f32, bool) + 'static>(
    slider: El,
    scale: Scale,
    value: f32,
    stands: bool,
    change: &Rc<F>,
) -> El {
    let hand = || Rc::clone(change);
    let (dragged, stepped, ended, set) = (hand(), hand(), hand(), hand());
    slider
        // A finger that goes across it moves the page.
        .touch_drag_axis(!stands)
        .on_drag(move |state: &mut S, drag, tx| {
            drag_to(scale, value, stands, drag, tx, |to, done| {
                dragged(state, to, done);
            });
        })
        .on_step(move |state: &mut S, steps, _| {
            #[expect(clippy::cast_precision_loss, reason = "one or ten steps")]
            let to = scale.fit(scale.fit(value) + steps as f32 * scale.nudge());
            stepped(state, to, true);
        })
        .on_step_limit(move |state: &mut S, last, _| {
            ended(
                state,
                scale.fit(if last { scale.high } else { scale.low }),
                true,
            );
        })
        .on_set_value(move |state: &mut S, to, _| {
            #[expect(clippy::cast_possible_truncation, reason = "a number on a slider")]
            set(state, scale.fit(to as f32), true);
        })
}

/// One event of a drag. A press on the handle takes hold of it where it is, and one beside it
/// brings it there.
fn drag_to(
    scale: Scale,
    value: f32,
    stands: bool,
    drag: &mut Drag,
    tx: &mut Tx,
    change: impl FnOnce(f32, bool),
) {
    let backward = drag.direction() == Direction::Rtl;
    let (along, width) = match (stands, backward) {
        (true, _) => (drag.h - drag.y, drag.h),
        (false, true) => (drag.w - drag.x, drag.w),
        (false, false) => (drag.x, drag.w),
    };
    if drag.phase == Phase::Down {
        let [handle, _] = HANDLE;
        let middle = handle * 0.5 + scale.share(value) * (width - handle).max(1.0);
        let off = along - middle;
        // The gaps belong to the handle: nobody hits 4 points.
        let held = off.abs() <= handle * 0.5 + GAP;
        // Kept for the rest of the drag: how far from its middle it is held, and where it was.
        drag.set_data_xy([if held { off } else { 0.0 }, value]);
        if held {
            return;
        }
    }
    let [off, before] = drag.data_xy();
    // The handle is where the pointer is, and not on its way there.
    tx.instant();
    if drag.cancelled() {
        change(before, true);
    } else {
        change(scale.at(along - off, width), drag.phase == Phase::Up);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_stays_within_its_ends_and_on_its_steps() {
        let scale = |low, high, step| Scale { low, high, step };
        let plain = scale(0.0, 1.0, None);
        for (value, fitted) in [(-1.0, 0.0), (0.3, 0.3), (7.0, 1.0), (f32::NAN, 0.0)] {
            assert!((plain.fit(value) - fitted).abs() < 1e-6, "{value}");
        }
        let steps = scale(1.0, 2.0, Some(0.3));
        for (value, fitted) in [(1.1, 1.0), (1.2, 1.3), (1.99, 1.9), (2.0, 1.9)] {
            assert!((steps.fit(value) - fitted).abs() < 1e-5, "{value}");
        }
        // Ends that make no sense, and a width that does not either.
        for odd in [scale(3.0, 1.0, None), scale(1.0, 1.0, Some(0.0))] {
            let odd = odd.sound();
            assert!(odd.share(2.0).abs() < 1e-6);
            assert!(odd.at(f32::NAN, 0.0).is_finite());
        }
        // Ticks between the middles of the round ends, without the one that has the dot.
        let quarters = scale(0.0, 1.0, Some(0.25));
        let ticks: Vec<f32> = quarters.ticks(116.0).collect();
        assert_eq!(ticks, [8.0, 33.0, 58.0, 83.0]);
        assert_eq!(steps.ticks(116.0).count(), 4);
        for none in [
            plain,
            scale(0.0, 1.0, Some(0.05)),
            scale(0.0, 1.0, Some(0.0)),
            scale(0.0, 1.0, Some(f32::NAN)),
            scale(1.0, 1.0, Some(1.0)),
        ] {
            assert_eq!(none.ticks(116.0).count(), 0, "{none:?}");
        }
        // The handle's middle goes from 2 to 98 on a slider 100 long.
        assert!((plain.at(2.0, 100.0)).abs() < 1e-6);
        assert!((plain.at(50.0, 100.0) - 0.5).abs() < 1e-6);
        assert!((plain.at(98.0, 100.0) - 1.0).abs() < 1e-6);
    }
}
