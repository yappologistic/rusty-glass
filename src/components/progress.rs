//! How far work has come.

use std::fmt;
use std::rc::Rc;

use rune::{Color, El, IntersectionSpec, LineCap, Live, Shape};

use super::Ground;
use crate::piece::length;
use crate::progress::{Form, PARTS, ProgressLives};
use crate::selection::either;
use crate::stage::Stage;

/// `LinearProgressIndicatorTokens.kt`: `ActiveThickness`, `TrackActiveSpace` and `StopSize`, of
/// which the first two are those of `CircularProgressIndicatorTokens.kt` too.
const THICK: f32 = 4.0;
const GAP: f32 = 4.0;
const STOP: f32 = 4.0;
/// `ProgressIndicator.kt`, `LinearIndicatorWidth`, and `CircularProgressIndicatorTokens.kt`, `Size`.
const BAR: f32 = 240.0;
const RING: f32 = 40.0;
/// Corners of the line that a ring is drawn as. On one 240 wide it is nowhere more than 1/50 of a
/// point beside the circle.
const CORNERS: u8 = 180;

/// How far work has come, as a bar or a ring (`ProgressIndicatorTokens.kt`, and the token files of
/// both), on glass or on a page.
///
/// With a [`value`](Self::value) it says how much is done. Without one something is going on, and
/// nobody knows for how long. It goes over from one to the other without a jump, so an app writes
/// what it knows: nothing at first, and a value once the server has said how much there is.
///
/// It is opaque and lies on its [`Ground`], like a [`Slider`](super::Slider), whose colours it has:
/// the accent of the scheme, moved toward the ink where it could not be seen over everything. Glass
/// is for what can be pressed, so an indicator is no glass itself.
///
/// Where motion is reduced a value is there at once, and work of unknown length is a whole bar or
/// ring that slowly gets fainter and stronger. An indicator that is out of sight, scrolled away or on
/// a piece that is not [`shown`](crate::Piece::shown), asks for no frames, and neither does one
/// whose value stands still.
///
/// A symbol for work of less than a fifth of a second only flickers: show it when the work has
/// taken that long. Below five seconds Material has its loading indicator, which this crate does
/// not draw. A ring takes its place.
///
/// ```
/// use rune::{Color, El, row};
/// use rusty_glass::Stage;
/// use rusty_glass::components::{Progress, Toolbar};
/// use rusty_glass::material3::Seed;
///
/// struct Download { glass: Stage, done: u64, size: Option<u64> }
///
/// fn state(download: &Download) -> El {
///     let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(false);
///     let mut group = download.glass.group("download");
///     let share = download.size.map(|size| download.done as f32 / size as f32);
///     let progress = Progress::linear("done", "Download").value(share);
///     let bar = Toolbar::new(&scheme, "download", "Download")
///         .child(|ground| row().px(16.0).child(progress.on(ground)))
///         .el(&mut group);
///     group.el(row().child(bar))
/// }
/// # let _ = state(&Download { glass: Stage::new(), done: 3, size: Some(9) });
/// ```
pub struct Progress {
    key: String,
    label: String,
    value: Option<f32>,
    ring: bool,
    size: f32,
    spoken: Option<String>,
}

impl fmt::Debug for Progress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Progress")
            .field("key", &self.key)
            .field("value", &self.value)
            .field("ring", &self.ring)
            .finish_non_exhaustive()
    }
}

impl Progress {
    /// A bar, for work that something on the page waits for. `label` says what goes on, to screen
    /// readers. `key` tells it from every other indicator of the window.
    pub fn linear(key: &str, label: impl Into<String>) -> Self {
        Self::new(key, label.into(), false, BAR)
    }

    /// A ring, for a small place: a row, a card, a button that was pressed.
    pub fn circular(key: &str, label: impl Into<String>) -> Self {
        Self::new(key, label.into(), true, RING)
    }

    fn new(key: &str, label: String, ring: bool, size: f32) -> Self {
        Self {
            key: key.to_owned(),
            label,
            value: None,
            ring,
            size,
            spoken: None,
        }
    }

    /// How much is done, from 0 to 1, or `None` while nobody knows. A new value is reached on a
    /// spring.
    #[must_use]
    pub fn value(mut self, value: impl Into<Option<f32>>) -> Self {
        // What is no number says nothing, such as a share of nothing.
        let value = value.into().filter(|value| !value.is_nan());
        self.value = value.map(|value| value.clamp(0.0, 1.0));
        self
    }

    /// How long the bar is, or how wide the ring, in points: 240 and 40 without this. A ring that is
    /// smaller than 40 is thinner in proportion.
    #[must_use]
    pub fn size(mut self, points: f32) -> Self {
        self.size = length(points);
        self
    }

    /// What a screen reader says for the value, such as "3 of 12 files". Without this it says the
    /// number.
    #[must_use]
    pub fn spoken(mut self, words: impl Into<String>) -> Self {
        self.spoken = Some(words.into());
        self
    }

    /// The indicator on its ground.
    #[must_use = "an element is there only where the view lays it out"]
    pub fn on(self, ground: &Ground<'_>) -> El {
        let form = self.form();
        let (lives, alive) = ground.stage().progress(&self.key, |progress, env| {
            progress.aim(form, self.value, env)
        });
        let accent = ground.accent(ground.scheme().primary);
        let track = ground.track();
        let face = if self.ring {
            ring(self.size, &form, &lives, [accent, track])
        } else {
            let bar = |at: usize| bar(ground, &form, &lives, at);
            rune::el()
                .size(self.size, THICK)
                .child(either([bar(0), bar(1)]).inert())
        };
        let (stage, key) = (ground.stage().clone(), self.key.clone());
        // Rune says once that something came in sight. Where an app begins with a new stage this is
        // another element, and hears it again.
        let watch = rune::el()
            .key(format!("{:p}", Rc::as_ptr(&alive)))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .a11y_hidden()
            // The smallest part of it that shows is enough. It starts as if out of sight.
            .on_intersection_any(IntersectionSpec::default(), move |entry, tx| {
                // Holds it in the stage for as long as this element is there.
                let _: &Rc<()> = &alive;
                see(&stage, &key, entry.is_intersecting);
                tx.live_only();
            });
        let mut indicator = face
            .child(watch)
            .key(self.key)
            .role("progressbar")
            .label(self.label);
        if let Some(value) = self.value {
            indicator = indicator.range_value(f64::from(value), 0.0, 1.0);
        }
        if let Some(words) = self.spoken {
            indicator = indicator.a11y_value(words);
        }
        indicator
    }

    fn form(&self) -> Form {
        if !self.ring {
            return Form {
                length: self.size,
                thick: THICK,
                gap: GAP,
                ring: false,
            };
        }
        let small = (self.size / RING).min(1.0);
        let thick = THICK * small;
        Form {
            length: (self.size - thick) * std::f32::consts::PI,
            thick,
            gap: GAP * small,
            ring: true,
        }
    }
}

fn see(stage: &Stage, key: &str, seen: bool) {
    stage.progress(key, |progress, _| progress.see(seen));
}

/// A bar that runs to the right, or `at` 1 to the left.
fn bar(ground: &Ground<'_>, form: &Form, lives: &ProgressLives, at: usize) -> El {
    let accent = ground.accent(ground.scheme().primary);
    let track = ground.track();
    let part = |rect: &Live<[f32; 4]>| {
        rune::el()
            .pin(Some(0.0), Some(0.0), None, None)
            .unmirrored()
            .pixel_snap(false)
            .live_rect(rect)
            .radius(form.thick * 0.5)
    };
    let end = if at == 0 { form.length - STOP } else { 0.0 };
    let stop = rune::el()
        .absolute(end, (form.thick - STOP) * 0.5)
        .unmirrored()
        .size(STOP, STOP)
        .radius(STOP * 0.5)
        .live_opacity(&lives.known);
    let stop = ground.filled(stop, accent);
    let parts = lives.bars.get(at).into_iter().flatten().enumerate();
    rune::el()
        .size(form.length, form.thick)
        .children(parts.map(|(place, rect)| {
            // The track comes first, in three parts, and then the two lines.
            if place + 2 < PARTS {
                part(rect).fill(track)
            } else {
                ground
                    .filled(part(rect), accent)
                    .live_opacity(&lives.strength)
            }
        }))
        .child(stop)
}

/// A ring that begins at the top and goes round with the clock, wherever a line begins.
fn ring(size: f32, form: &Form, lives: &ProgressLives, [accent, track]: [Color; 2]) -> El {
    let radius = ((size - form.thick) * 0.5).max(0.0);
    let round = |color: Color, span: &Live<[f32; 2]>| {
        let points: Vec<[f32; 2]> = (0..=CORNERS)
            .map(|at| {
                let angle = f32::from(at) / f32::from(CORNERS) * std::f32::consts::TAU;
                let (sin, cos) = angle.sin_cos();
                [size * 0.5 + radius * sin, size * 0.5 - radius * cos]
            })
            .collect();
        rune::el()
            .absolute(0.0, 0.0)
            .size(size, size)
            .shape(Shape::new().stroke_with(points, false, form.thick, LineCap::Round, color))
            .live_trim(span)
    };
    let both = rune::el()
        .size(size, size)
        .live_rotation(&lives.turn)
        .child(round(track, &lives.track).live_opacity(&lives.known))
        .child(round(accent, &lives.arc).live_opacity(&lives.strength));
    rune::el()
        .size(size, size)
        .child(both.inert().a11y_hidden())
}
