//! On or off.

use std::fmt;

use rune::{El, IntoPressHandler, TxHandler};

use super::{Ground, RING, TARGET};
use crate::material3::{MotionScheme, state};

/// `SwitchTokens.kt`.
const TRACK: [f32; 2] = [52.0, 32.0];
const OUTLINE: f32 = 2.0;
const HANDLE: [f32; 2] = [16.0, 24.0];
const PRESSED: f32 = 28.0;

/// A switch that lies on glass (`SwitchTokens.kt`).
///
/// Switched on, its track is opaque. Switched off, it lets the glass through, and its outline is an
/// ink of the glass. So both can be seen whatever moves behind.
///
/// ```
/// use rune::{Color, El, row};
/// use rusty_glass::Stage;
/// use rusty_glass::components::{Switch, Toolbar};
/// use rusty_glass::material3::Seed;
///
/// struct Camera { glass: Stage, grid: bool }
///
/// fn options(camera: &Camera) -> El {
///     let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(true);
///     let mut group = camera.glass.group("options");
///     let grid = Switch::new("grid", "Grid", camera.grid)
///         .on_press(|camera: &mut Camera| camera.grid = !camera.grid);
///     let bar = Toolbar::new(&scheme, "options", "Options")
///         .child(|ground| grid.on(ground))
///         .el(&mut group);
///     group.el(row().child(bar))
/// }
/// # let _ = options(&Camera { glass: Stage::new(), grid: true });
/// ```
pub struct Switch {
    key: String,
    label: String,
    on: bool,
    disabled: bool,
    press: Option<TxHandler>,
}

impl fmt::Debug for Switch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Switch")
            .field("key", &self.key)
            .field("on", &self.on)
            .finish_non_exhaustive()
    }
}

impl Switch {
    /// A switch named `label`, which is `on` or not.
    pub fn new(key: &str, label: impl Into<String>, on: bool) -> Self {
        Self {
            key: key.to_owned(),
            label: label.into(),
            on,
            disabled: false,
            press: None,
        }
    }

    /// Greys it out and stops it from answering.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What a press does. Any handler that [`El::on_press`](rune::El::on_press) takes.
    #[must_use]
    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.press = Some(handler.into_tx_handler());
        self
    }

    /// The switch on its ground.
    #[must_use = "an element is there only where the view lays it out"]
    pub fn on(self, ground: &Ground<'_>) -> El {
        let scheme = ground.scheme();
        let [width, height] = TRACK;
        let [small, large] = HANDLE;
        let quiet = ground.quiet();
        let (track, outline, side) = if self.on {
            // `DisabledSelectedTrackColor`: one that cannot be used has no colour.
            let track = if self.disabled {
                ground.line()
            } else {
                ground.accent(scheme.primary)
            };
            (track, track, large)
        } else {
            (ground.hovered(), quiet, small)
        };
        // At rest, and under the pointer or with the keyboard: `SelectedHoverHandleColor` and
        // `UnselectedHoverHandleColor`, which are those of focus and press as well.
        let [handle, met] = if self.on {
            [scheme.on_primary, scheme.primary_container].map(|ink| Ground::over(track, ink))
        } else {
            [quiet, ground.line()]
        };
        let from = (height - side) * 0.5;
        let left = if self.on { width - side - from } else { from };
        let grip = rune::el()
            .absolute(left, from)
            .size(side, side)
            // Round at every size on the way: the radius would be there before the size.
            .radius(PRESSED)
            .frame_motion(MotionScheme::EXPRESSIVE.fast_spatial)
            .fill(handle)
            .motion(MotionScheme::EXPRESSIVE.fast_effects);
        let grip = if self.disabled {
            grip
        } else {
            grip.group_fill(met)
        };
        let mut face = rune::el()
            .size(width, height)
            .radius(height * 0.5)
            .motion(MotionScheme::EXPRESSIVE.fast_effects)
            .fill(track)
            .border(OUTLINE, outline)
            .focus_ring(RING[0], RING[0], ground.line())
            .child(ground.squeezed(grip, [PRESSED / side; 2]));
        if self.disabled {
            face = face.layer_opacity(state::DISABLED);
        }
        let switch = rune::row()
            .key(&*self.key)
            .size(width, TARGET)
            .center()
            .role("switch")
            .label(self.label)
            .checked(self.on)
            .disabled(self.disabled)
            .focusable(true)
            .press_on_return()
            .no_focus_ring()
            .hover_group()
            .press_group()
            .child(ground.paced(face));
        match self.press {
            Some(press) if !self.disabled => switch.on_press(press),
            _ => switch,
        }
    }
}
