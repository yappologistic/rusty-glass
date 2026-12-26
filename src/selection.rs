//! A solid marker that slides over a bar of choices.
//!
//! The marker is content on the glass and not glass itself: glass on glass has nothing left to
//! show (<https://developer.apple.com/videos/play/wwdc2025/219/>). Its two edges move on their own
//! springs. The one in front is quick and the one behind is slow, so the marker stretches on its
//! way and comes together where it stops.
//!
//! What stands on the bar is laid out twice: once in the ink of the glass, and once in the ink of
//! the marker, inside the marker, which cuts it off at its own edge. So each icon changes colour
//! exactly where the marker covers it, and at no moment is there a mixed colour.

use std::fmt;
use std::rc::{Rc, Weak};

use rune::{Color, Direction, El, Live, Orientation, Tx};

use crate::env::Env;
use crate::group::opposite;
use crate::motion::{LEAD, TRAIL, Value};
use crate::piece::{self, Axis};
use crate::stage::Stage;

/// Farthest the marker goes past the ends of the bar, in points.
const SLACK: f32 = 4.0;

type Make = Box<dyn Fn(&Live<Color>) -> El>;

struct Cell {
    length: f32,
    label: String,
    make: Make,
}

/// A row or column of choices with one marked. A row runs from left to right in the order it is
/// written, also where Rune mirrors what is around it, unless it
/// [follows the direction](Self::follows_direction).
///
/// ```
/// use rune::{Color, El, TextStyle, text};
/// use rusty_glass::{Glass, Selection, Stage};
///
/// struct App { glass: Stage, page: usize }
///
/// fn tabs(app: &App) -> El {
///     let mut bar = app.glass.group("tabs");
///     let tabs = bar.piece("tabs", Glass::regular(Color::WHITE, Color::BLACK));
///     let mut choices = Selection::new(&app.glass, "tabs", Some(app.page), &tabs.ink())
///         .thickness(40.0)
///         .marker(Color::BLACK, Color::WHITE);
///     for name in ["Songs", "Albums"] {
///         choices = choices.cell(96.0, name, move |ink| {
///             text(name).font(TextStyle::new(14.0, 500.0)).live_text_color(ink)
///         });
///     }
///     let choices = choices.on_choose(|app: &mut App, page, _| app.page = page);
///     let piece = tabs.pill().size(200.0, 48.0).child(choices).el();
///     bar.el(rune::row().child(piece))
/// }
/// # let _ = tabs(&App { glass: Stage::new(), page: 0 });
/// ```
pub struct Selection {
    stage: Stage,
    key: String,
    /// What the stage and Rune know it by, in the whole window.
    place: String,
    label: Option<String>,
    selected: Option<usize>,
    axis: Axis,
    follows: bool,
    /// The role of the row and that of a choice.
    roles: [&'static str; 2],
    thickness: f32,
    target: f32,
    radius: Option<f32>,
    fill: Color,
    on_fill: Color,
    hover: Option<Color>,
    ring: Option<Color>,
    ink: Live<Color>,
    cells: Vec<Cell>,
}

impl fmt::Debug for Selection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Selection")
            .field("key", &self.key)
            .field("selected", &self.selected)
            .field("cells", &self.cells.len())
            .finish_non_exhaustive()
    }
}

impl Selection {
    /// Choices on a piece whose ink is `ink`. `selected` counts from 0. `None` marks nothing. `key`
    /// tells it from every other selection of the window, also from those in other groups.
    pub fn new(stage: &Stage, key: &str, selected: Option<usize>, ink: &Live<Color>) -> Self {
        Self {
            stage: stage.clone(),
            key: key.to_owned(),
            place: key.to_owned(),
            label: None,
            selected,
            axis: Axis::X,
            follows: false,
            roles: ["radiogroup", "radio"],
            thickness: 40.0,
            target: 0.0,
            radius: None,
            fill: Color::WHITE,
            on_fill: Color::BLACK,
            hover: None,
            ring: None,
            ink: ink.clone(),
            cells: Vec::new(),
        }
    }

    /// The name it has in the window, where its key is only its own in a group.
    pub(crate) fn known_as(mut self, place: String) -> Self {
        self.place = place;
        self
    }

    /// The choices are places to go to, and not values: what Material says to a screen reader for
    /// its bar and its rail (`Role.Tab` in Compose's `NavigationBar.kt` and `NavigationRail.kt`).
    pub(crate) fn places(mut self) -> Self {
        self.roles = ["tablist", "tab"];
        self
    }

    /// Name of the whole bar for screen readers.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The choices stand under each other.
    #[must_use]
    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Y;
        self
    }

    /// The row begins where a line does: with the first choice at the right where the view is laid
    /// out from right to left ([`El::dir`](rune::El::dir)). The keys turn with it. `make` of a
    /// [`cell`](Self::cell) is called three times then.
    #[must_use]
    pub fn follows_direction(mut self) -> Self {
        self.follows = true;
        self
    }

    /// Height of a row, width of a column, in points.
    #[must_use]
    pub fn thickness(mut self, points: f32) -> Self {
        self.thickness = piece::length(points);
        self
    }

    /// How far across a choice answers a press, if that is more than the thickness. The piece has
    /// to be as large.
    #[must_use]
    pub fn target(mut self, points: f32) -> Self {
        self.target = piece::length(points);
        self
    }

    /// Corner radius of the marker. Half its shorter side without this.
    #[must_use]
    pub fn radius(mut self, points: f32) -> Self {
        self.radius = Some(piece::length(points));
        self
    }

    /// Colour of the marker and of what it covers. `fill` has to be opaque: the choice under it is
    /// there twice, once in each ink, and a translucent marker would show both.
    /// [`Env::chosen`](crate::Env::chosen) gives such a pair for a glass.
    #[must_use]
    pub fn marker(mut self, fill: Color, ink: Color) -> Self {
        self.fill = fill;
        self.on_fill = ink;
        self
    }

    /// Colour under a choice that the pointer is over, in the shape of the marker: an answer before
    /// the press, as [`material3::state`](crate::material3::state) describes it. It has to be
    /// opaque. [`Env::fill`](crate::Env::fill) with the share
    /// [`HOVER`](crate::material3::state::HOVER) gives it. The marked choice has the marker and
    /// shows nothing more, and a finger does not hover.
    #[must_use]
    pub fn hover(mut self, fill: Color) -> Self {
        self.hover = Some(fill);
        self
    }

    /// Colour of the focus ring, which lies on the glass around a choice: the ink of the glass.
    /// [`Env::ink_at`](crate::Env::ink_at) gives it. [`Env::ring`](crate::Env::ring) is made for the
    /// page and may not show here, so without this there is a second stroke in its opposite.
    #[must_use]
    pub fn ring(mut self, color: Color) -> Self {
        self.ring = Some(color);
        self
    }

    /// Adds a choice, `length` points long. `make` builds what stands in it and is called twice,
    /// once for each ink. It must give the same layout both times. `label` is for screen readers.
    /// A length of less than nothing, or that is no number, is no room.
    #[must_use]
    pub fn cell(
        mut self,
        length: f32,
        label: impl Into<String>,
        make: impl Fn(&Live<Color>) -> El + 'static,
    ) -> Self {
        self.cells.push(Cell {
            length: piece::length(length),
            label: label.into(),
            make: Box::new(make),
        });
        self
    }

    /// The element. `choose` is told which choice was pressed, or reached with an arrow key.
    #[must_use = "an element is there only where the view lays it out"]
    pub fn on_choose<S: 'static>(self, choose: impl Fn(&mut S, usize, &mut Tx) + 'static) -> El {
        let choose = Rc::new(choose);
        let total: f32 = self.cells.iter().map(|c| c.length).sum();
        let span = self.selected.and_then(|index| {
            let start: f32 = self.cells.iter().take(index).map(|c| c.length).sum();
            let cell = self.cells.get(index)?;
            Some([start, start + cell.length])
        });
        let (axis, thickness, on_fill) = (self.axis, self.thickness, self.on_fill);
        let (lives, alive) = self.stage.marker(&self.place, |marker, env| {
            marker.aim((axis, thickness, total), span, on_fill, env);
            marker.hold()
        });
        let (ring, inverse) = match self.ring {
            Some(ring) => (ring, None),
            None => (self.stage.env().ring, Some(opposite(self.stage.env().ring))),
        };
        let line = || match axis {
            Axis::X => rune::row().size(total, thickness),
            Axis::Y => rune::col().size(thickness, total),
        };
        let place = |cell: &Cell| {
            let cell_box = match axis {
                Axis::X => rune::row().size(cell.length, thickness),
                Axis::Y => rune::row().size(thickness, cell.length),
            };
            cell_box.items_center().justify_center()
        };
        let short = self
            .cells
            .iter()
            .fold(thickness, |least, cell| least.min(cell.length));
        let radius = self.radius.unwrap_or(short * 0.5);

        // Shares its hover with the choice that takes the presses, which lies on top of everything.
        let hovers = |index: usize| format!("{}/{index}/hover", self.place);
        let answers = self.hover.map(|fill| {
            line()
                .absolute(0.0, 0.0)
                .a11y_hidden()
                .children(self.cells.iter().enumerate().map(|(index, cell)| {
                    let place = place(cell);
                    place
                        .hover_group_shared(hovers(index))
                        .hover_group_pointer()
                        .child(
                            rune::el()
                                .w_full()
                                .h_full()
                                .radius(radius)
                                .fill(Color::TRANSPARENT)
                                .group_fill(fill),
                        )
                }))
        });
        let below = line().children(
            self.cells
                .iter()
                .map(|c| place(c).child((c.make)(&self.ink))),
        );
        let marker = |way: &WayLives| {
            let covered = line()
                .absolute(0.0, 0.0)
                .unmirrored()
                .live_offset(&way.shift)
                .children(
                    self.cells
                        .iter()
                        .map(|c| place(c).child((c.make)(&lives.ink))),
                );
            rune::el()
                .pin(Some(0.0), Some(0.0), None, None)
                .unmirrored()
                // It glides, and does not go from pixel to pixel.
                .pixel_snap(false)
                .live_rect(&way.rect)
                .live_opacity(&lives.opacity)
                .fill(self.fill)
                .clip_rounded(radius)
                .inert()
                .a11y_hidden()
                .child(covered)
        };
        let follows = self.follows && axis == Axis::X;
        let marker = if follows {
            either(
                [total, thickness],
                [marker(&lives.forward), marker(&lives.backward)],
            )
        } else {
            marker(&lives.forward)
        };
        let marker = marker.on_layout_any(move |_, tx| {
            // Holds the marker in the stage for as long as this element is there.
            let _: &Rc<()> = &alive;
            tx.live_only();
        });
        // One stop for Tab. The arrow keys go from choice to choice and choose, which is what a
        // group of radio buttons does everywhere, and tabs whose page is there at once
        // (https://www.w3.org/WAI/ARIA/apg/patterns/tabs/).
        let [group, choice] = self.roles;
        let target = self.target.max(thickness);
        let beyond = (thickness - target) * 0.5;
        let mut keys = match axis {
            Axis::X => rune::row().absolute(0.0, beyond).size(total, target),
            Axis::Y => rune::col().absolute(beyond, 0.0).size(target, total),
        };
        keys = keys
            .role(group)
            .orientation(match axis {
                Axis::X => Orientation::Horizontal,
                Axis::Y => Orientation::Vertical,
            })
            .focus_group()
            .children(self.cells.iter().enumerate().map(|(index, cell)| {
                let choose = choose.clone();
                let key = format!("{}/{index}", self.key);
                let reach = match axis {
                    Axis::X => rune::row().size(cell.length, target),
                    Axis::Y => rune::row().size(target, cell.length),
                };
                // The ring goes around what the marker would cover and not around the target.
                let ringed = place(cell)
                    .radius(radius)
                    .inert()
                    .a11y_hidden()
                    .focus_ring(2.0, 0.0, ring)
                    .children(inverse.map(|inverse| {
                        // Around the first: inside of it the marker may have its colour.
                        let stroke = rune::el().w_full().h_full().radius(radius);
                        stroke.focus_ring(1.0, 2.0, inverse)
                    }));
                let reach = if self.hover.is_some() {
                    reach
                        .hover_group_shared(hovers(index))
                        .hover_group_pointer()
                } else {
                    reach
                };
                let chosen = self.selected == Some(index);
                let reach = if choice == "radio" {
                    reach.checked(chosen)
                } else {
                    reach
                };
                reach
                    .items_center()
                    .justify_center()
                    .child(ringed)
                    .key(key)
                    .label(cell.label.clone())
                    .role(choice)
                    .focus_selected(chosen)
                    .focusable(true)
                    .press_on_return()
                    .no_focus_ring()
                    .on_press(move |state: &mut S, tx: &mut Tx| choose(state, index, tx))
            }));
        if let Some(label) = self.label {
            keys = keys.label(label);
        }
        // The first two are pictures of the third, which has the names and takes the presses.
        let whole = if follows {
            line()
        } else {
            // The marker is placed from the left, so nothing here may be mirrored.
            line().dir(Direction::Ltr)
        };
        whole
            .children(answers)
            .child(
                below
                    .absolute(0.0, 0.0)
                    .pixel_snap(false)
                    .inert()
                    .a11y_hidden(),
            )
            .child(marker)
            .child(keys)
    }
}

/// `forward` where Rune lays out from left to right and `backward` where it does from right to left,
/// each as large as the row and placed from the left.
///
/// Live values are not mirrored, and nobody is told the direction before the frame after the one
/// that is laid out by it. So both are there, side by side, in a window through which one of them is
/// seen. The layout itself puts the right one there, in the very first frame too.
pub(crate) fn either([width, height]: [f32; 2], [forward, backward]: [El; 2]) -> El {
    // The marker goes past the ends of the row by that much.
    let wide = width + 2.0 * SLACK;
    let half = |marker: El| {
        rune::el().size(wide, height).shrink_by(0.0).child(
            rune::el()
                .absolute(SLACK, 0.0)
                .size(width, height)
                .child(marker),
        )
    };
    rune::el()
        .absolute(-SLACK, 0.0)
        .size(wide, height)
        .clip_x()
        .inert()
        .a11y_hidden()
        .child(
            rune::row()
                .absolute(0.0, 0.0)
                .unmirrored()
                .size(2.0 * wide, height)
                .child(half(forward))
                .child(half(backward)),
        )
}

/// Where the marker is, from the left end of the row, and how far back what it covers goes in it.
#[derive(Clone, Debug)]
struct WayLives {
    rect: Live<[f32; 4]>,
    shift: Live<[f32; 2]>,
}

impl WayLives {
    fn new() -> Self {
        Self {
            rect: Live::new([0.0; 4]),
            shift: Live::new([0.0; 2]),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct MarkerLives {
    /// In a row that runs to the right, or down, and in one that runs to the left.
    forward: WayLives,
    backward: WayLives,
    opacity: Live<f32>,
    ink: Live<Color>,
}

/// The marker of one selection, across frames.
#[derive(Debug)]
pub(crate) struct Marker {
    key: Rc<str>,
    alive: Weak<()>,
    axis: Axis,
    thickness: f32,
    /// Length of the whole bar.
    total: f32,
    low: Value,
    high: Value,
    /// Whether the marker goes toward higher positions, so that its high edge leads.
    onward: bool,
    shown: Value,
    lives: MarkerLives,
}

impl Marker {
    pub(crate) fn new(key: &str) -> Self {
        Self {
            key: key.into(),
            alive: Weak::new(),
            axis: Axis::X,
            thickness: 0.0,
            total: 0.0,
            low: Value::resting(0.0),
            high: Value::resting(0.0),
            onward: true,
            shown: Value::resting(0.0),
            lives: MarkerLives {
                forward: WayLives::new(),
                backward: WayLives::new(),
                opacity: Live::new(0.0),
                ink: Live::new(Color::BLACK),
            },
        }
    }

    pub(crate) fn is(&self, key: &str) -> bool {
        &*self.key == key
    }

    pub(crate) fn alive(&self) -> bool {
        self.alive.strong_count() > 0
    }

    fn hold(&mut self) -> (MarkerLives, Rc<()>) {
        let alive = self.alive.upgrade().unwrap_or_default();
        self.alive = Rc::downgrade(&alive);
        (self.lives.clone(), alive)
    }

    fn aim(
        &mut self,
        (axis, thickness, total): (Axis, f32, f32),
        span: Option<[f32; 2]>,
        ink: Color,
        env: &Env,
    ) {
        let first = !self.alive();
        self.axis = axis;
        self.thickness = thickness;
        self.total = total;
        self.lives.ink.set(ink);
        self.shown.to = if span.is_some() { 1.0 } else { 0.0 };
        if let Some([low, high]) = span {
            if self.low.to.to_bits() != low.to_bits() || self.high.to.to_bits() != high.to_bits() {
                self.onward = low + high > self.low.at + self.high.at;
            }
            self.low.to = low;
            self.high.to = high;
            // It appears where it is wanted, and does not come sliding in from elsewhere.
            if first || env.reduced_motion || self.shown.at <= 0.0 {
                self.low.snap();
                self.high.snap();
            }
        }
        if first {
            self.shown.snap();
            self.publish();
        }
    }

    fn rests(&self) -> bool {
        self.low.rests() && self.high.rests() && self.shown.rests()
    }

    /// Returns whether it will look different in the next frame.
    pub(crate) fn step(&mut self, dt: f32) -> bool {
        if self.rests() {
            // It may have been moved without motion since the last frame.
            self.publish();
            return false;
        }
        let (low, high) = if self.onward {
            (TRAIL, LEAD)
        } else {
            (LEAD, TRAIL)
        };
        self.low.step(low, dt, 0.02);
        self.high.step(high, dt, 0.02);
        self.shown.step(crate::motion::EFFECT, dt, 0.002);
        self.publish();
        true
    }

    fn publish(&self) {
        // Past the ends of the bar it gives way softly, and stays on the glass.
        let soft = |v: f32| {
            let past = v - v.clamp(0.0, self.total);
            v - past + SLACK * (past / SLACK).tanh()
        };
        let (low, high) = (soft(self.low.at), soft(self.high.at));
        let length = (high - low).max(1.0);
        // The copy inside goes back by as much as the marker goes on. In steps this fine both sums
        // are exact, and the copy stands on the original to the last digit.
        let fine = |v: f32| (v * 256.0).round() / 256.0;
        let (low, length) = (fine(low), fine(length));
        let turned = fine(self.total) - low - length;
        for (way, low) in [(&self.lives.forward, low), (&self.lives.backward, turned)] {
            let (rect, shift) = match self.axis {
                Axis::X => ([low, 0.0, length, self.thickness], [-low, 0.0]),
                Axis::Y => ([0.0, low, self.thickness, length], [0.0, -low]),
            };
            way.rect.set(rect);
            way.shift.set(shift);
        }
        self.lives.opacity.set(self.shown.at);
    }
}
