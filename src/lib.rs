//! Liquid glass and Material 3 for the [Rune](https://github.com/anomalyco/rune) user interface
//! framework.
//!
//! Material says what an app looks like: colour, type, shape, motion. Glass is what the few parts
//! that float over it are made of: bars, menus, buttons. It bends, blurs and tints what is behind
//! it, pieces of it join and part like drops, and what stands on it can always be read.
//!
//! # An application with glass
//!
//! Three things make glass appear. The state of the window holds a [`Stage`], the view puts
//! [`components`] or pieces of its own in a [`Group`], and [`GlassCompositor`] draws them.
//!
//! ```no_run
//! use rune::{App, AppSpec, Color, Cx, El, el, row};
//! use rusty_glass::components::Button;
//! use rusty_glass::material3::{Role, Scheme, Seed};
//! use rusty_glass::{Env, GlassCompositor, Stage};
//!
//! struct Notes {
//!     glass: Stage,
//!     scheme: Scheme,
//!     saved: bool,
//! }
//!
//! impl Default for Notes {
//!     fn default() -> Self {
//!         let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(false);
//!         Self { glass: Stage::new(), scheme, saved: false }
//!     }
//! }
//!
//! fn view(notes: &Notes, cx: &mut Cx<Notes>) -> El {
//!     // What the person asked of the system: less motion, less transparency, more contrast.
//!     notes.glass.set_env(Env::of(cx, notes.scheme.on_surface));
//!     let mut group = notes.glass.group("actions");
//!     let save = Button::new(&notes.scheme, "save", if notes.saved { "Saved" } else { "Save" })
//!         .color(Role::Primary)
//!         .on_press(|notes: &mut Notes| notes.saved = true)
//!         .el(&mut group);
//!     // What stands before the glass in the view is what shows through it.
//!     el().w_full()
//!         .h_full()
//!         .fill(notes.scheme.surface)
//!         .child(row().absolute(24.0, 24.0).child(group.el(row().child(save))))
//! }
//!
//! App::new(AppSpec::new("Notes", (480.0, 320.0), Notes::default, view))
//!     .compositor(GlassCompositor::new(|notes: &Notes| &notes.glass))
//!     .run();
//! ```
//!
//! # Where to look
//!
//! | For | See |
//! |---|---|
//! | buttons, bars, menus, sliders, ready to use | [`components`] |
//! | the kinds of glass, and which one carries what | [`Glass`], and [`material`] for the reasons |
//! | glass of your own, and making it move | [`Stage`], [`Group`], [`Piece`] |
//! | tabs, pages, any choice of one | [`Selection`] |
//! | how much glass, and what the system asks for | [`Env`] |
//! | content that scrolls under a bar | [`scroll_edge`], [`hard_scroll_edge`] |
//! | colours from one seed, type, shapes, springs | [`material3`] |
//! | glass in those colours | [`Scheme::glass`](material3::Scheme::glass) |
//! | the outline of joined pieces as numbers | [`mod@shape`] |
//! | an app that has a compositor of its own | [`GlassPass`] |
//! | a quicker first frame | [`warm`] |
//!
//! # Units
//!
//! Lengths are points, times seconds, and colours `rune::Color`, which holds linear light.
//! Contrast is the ratio of WCAG 2.2, from 1 to 21.
//!
//! # Safety
//!
//! There is no `unsafe` code, and nothing in the library unwraps or panics on purpose. A length
//! that is no number counts as 0. What a stage remembers of a group goes when its element has left
//! the view.

mod colour;
pub mod components;
mod compositor;
mod cpu;
mod edge;
mod env;
mod group;
pub mod material;
pub mod material3;
mod motion;
mod piece;
mod render;
mod selection;
pub mod shape;
mod stage;

pub use compositor::{GlassCompositor, GlassPass, Warming, warm};
pub use edge::{Edge, hard_scroll_edge, scroll_edge};
pub use env::Env;
pub use group::{Group, Piece};
pub use material::{BODY_CONTRAST, Glass, SYMBOL_CONTRAST, Variant};
pub use render::MAX_PIECES;
pub use selection::Selection;
pub use stage::Stage;

/// The examples of the README, so that they are compiled with the documentation tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

/// A piece whose element is thrown away would be a control that never shows, and nothing would say
/// so.
///
/// ```compile_fail
/// #![deny(unused_must_use)]
/// use rune::Color;
/// use rusty_glass::{Glass, Stage};
///
/// let stage = Stage::new();
/// let mut group = stage.group("tools");
/// group.piece("play", Glass::regular(Color::WHITE, Color::BLACK)).el();
/// ```
#[cfg(doctest)]
struct ForgottenElement;
