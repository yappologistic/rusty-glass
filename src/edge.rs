//! The end of content that scrolls under a bar: a soft one or a hard one.
//!
//! Soft is for glass that floats over a list and brings its own ground. Hard is for text that
//! stands beside the glass with nothing under it, for the pinned head of a table, and for a bar
//! with many controls. Use one of them in a list, never both, and none where nothing scrolls under
//! anything
//! (<https://developer.apple.com/design/human-interface-guidelines/scroll-views#Scroll-edge-effects>).
//!
//! Rune can fade the end of a scrolled list with a mask, which costs a layer the size of the
//! list, or blur it, which costs a pyramid. This lays a gradient of the page's own colour over
//! it: one quad. It works on a page of one colour, which is where bars with text need it.

use std::f32::consts::PI;

use rune::{Color, El};

use crate::piece::length;

/// Opacity under the bar. Glass for text keeps its contrast over anything, so this only calms the
/// picture a little. Much more and the glass has nothing left to show, and looks like plastic.
const UNDER: f32 = 0.30;
/// Points over which the content starts to fade, before the bar.
const LEAD: f32 = 24.0;
/// The last points under the bar, over which the content goes away altogether, so that nothing
/// shows cut in half between the bar and the end.
const LAST: f32 = 16.0;
/// Stops along a fade. The curve is a smoothstep, which has no visible start or end, and 6
/// straight pieces of it cannot be told from it.
const STOPS: u8 = 6;

/// Opacity of the hard end. Quiet text in 0.75 of sRGB on a page of 0.1, or the other way round,
/// keeps 4.5 to 1 on it, whatever scrolls underneath, and something can still be seen to scroll.
const HARD: f32 = 0.94;

/// Which end of the scrolled area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    /// Content passes away upward.
    Top,
    /// Content passes away downward.
    Bottom,
}

/// The fade for one end of a scrolled area, full width and `height` points high.
///
/// Put it over the list and under the bar, pinned to that end. `surface` is the colour of the
/// page and `beyond` the room between the bar and the end, where nothing shows any more. Let it
/// start 24 points before the bar. It takes no input.
///
/// ```
/// use rune::{Color, El, el};
/// use rusty_glass::{Edge, scroll_edge};
///
/// /// A bar 56 points high, 16 points above the end of the window.
/// fn page(list: El, bar: El) -> El {
///     let fade = scroll_edge(Edge::Bottom, Color::WHITE, 24.0 + 56.0 + 16.0, 16.0);
///     el().w_full()
///         .h_full()
///         .child(list)
///         .child(fade)
///         .child(bar.pin(Some(16.0), None, Some(16.0), Some(16.0)))
/// }
/// # let _ = page(el(), el());
/// ```
#[must_use = "an element is there only where the view lays it out"]
pub fn scroll_edge(edge: Edge, surface: Color, height: f32, beyond: f32) -> El {
    let height = length(height).max(1.0);
    let gone = (height - length(beyond)).max(0.0);
    let lead = LEAD.min(gone * 0.5);
    let last = LAST.min(gone * 0.5);
    let fade = |from: f32, to: f32, start: f32, along: f32| {
        (0..=STOPS).map(move |step| {
            let t = f32::from(step) / f32::from(STOPS);
            let eased = t * t * (3.0 - 2.0 * t);
            let color = Color {
                a: surface.a * (from + (to - from) * eased),
                ..surface
            };
            ((start + t * along) / height, color)
        })
    };
    let stops: Vec<(f32, Color)> = fade(0.0, UNDER, 0.0, lead)
        .chain(fade(UNDER, 1.0, gone - last, last))
        .chain([(1.0, surface)])
        .collect();
    // An angle of pi runs from top to bottom.
    let angle = match edge {
        Edge::Top => 0.0,
        Edge::Bottom => PI,
    };
    strip(edge, height).linear_gradient(angle, &stops)
}

/// The hard end of a scrolled area, full width and `height` points high: the page's own colour,
/// nearly opaque and even from the end to a straight boundary.
///
/// Put it where [`scroll_edge`] would be, and let it end where the bar does. `surface` is the
/// colour of the page. The page's own ink can be read on it over any content. It takes no input.
///
/// ```
/// use rune::{Color, el};
/// use rusty_glass::{Edge, hard_scroll_edge};
///
/// let head = el().w_full().h_full().child(hard_scroll_edge(Edge::Top, Color::WHITE, 64.0));
/// # let _ = head;
/// ```
#[must_use = "an element is there only where the view lays it out"]
pub fn hard_scroll_edge(edge: Edge, surface: Color, height: f32) -> El {
    strip(edge, length(height).max(1.0)).fill(Color {
        a: surface.a * HARD,
        ..surface
    })
}

/// An area at that end which takes no input.
fn strip(edge: Edge, height: f32) -> El {
    let (top, bottom) = match edge {
        Edge::Top => (Some(0.0), None),
        Edge::Bottom => (None, Some(0.0)),
    };
    rune::el()
        .pin(Some(0.0), top, Some(0.0), bottom)
        .h(height)
        .inert()
        .a11y_hidden()
}
