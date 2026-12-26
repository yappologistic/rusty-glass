//! What a control on glass has to know of the glass.

use std::cell::OnceCell;

use rune::{Color, El, Live};

use crate::colour::{self, Encoded};
use crate::env::{Air, Env};
use crate::group::Piece;
use crate::material::{BODY_CONTRAST, Film, Glass, Look, SYMBOL_CONTRAST};
use crate::material3::{Fill, Role, Scheme, state};
use crate::stage::Stage;

/// The glass that solid controls lie on: its ink, and opaque colours that can be told from it and
/// read on it, whatever moves behind.
///
/// [`Toolbar`](super::Toolbar) makes one for what it carries. A piece of the app's own gives one to
/// [`of`](Self::of), and a page or a dialog, where there is no glass, is one by
/// [`solid`](Self::solid).
///
/// ```
/// use rune::{Color, El, row};
/// use rusty_glass::Stage;
/// use rusty_glass::components::{Ground, Slider};
/// use rusty_glass::material3::Seed;
///
/// struct Player { glass: Stage, volume: f32 }
///
/// fn volume(player: &Player) -> El {
///     let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(false);
///     let mut group = player.glass.group("volume");
///     let piece = group.piece("volume", scheme.glass()).size(312.0, 64.0).pill();
///     let ground = Ground::of(&scheme, &piece);
///     let slider = Slider::new("level", "Volume", player.volume)
///         .width(264.0)
///         .on_change(|player: &mut Player, volume, _| player.volume = volume)
///         .on(&ground);
///     let piece = piece.child(slider).el();
///     group.el(row().child(piece))
/// }
/// # let _ = volume(&Player { glass: Stage::new(), volume: 0.4 });
/// ```
#[derive(Clone, Debug)]
pub struct Ground<'a> {
    scheme: &'a Scheme,
    stage: Stage,
    env: Env,
    glass: Glass,
    ink: Live<Color>,
    /// The look of an opaque page. Glass has one that depends on the conditions.
    page: Option<Look>,
    /// Its quiet ink and its films of the pointer and of a press, once something asks for them. All
    /// that lies on one bar has the same.
    layers: OnceCell<(Encoded, [Film; 2])>,
    /// Whether it is a bar that stands, which has no room for anything long that lies.
    standing: bool,
}

impl<'a> Ground<'a> {
    /// The ground that `piece` is. Make it before the piece gets the controls as its content.
    pub fn of(scheme: &'a Scheme, piece: &Piece<'_>) -> Self {
        Self::new(scheme, piece.stage(), piece.glass(), &piece.ink())
    }

    /// An opaque surface in the colours of `fill`, such as a page, a card or a dialog: Material's
    /// controls with no glass under them. Settings mostly stand on one, because glass is for what
    /// floats.
    ///
    /// ```
    /// use rune::{Color, El, col};
    /// use rusty_glass::Stage;
    /// use rusty_glass::components::{Ground, Switch};
    /// use rusty_glass::material3::{Fill, Seed};
    ///
    /// struct App { glass: Stage, sounds: bool }
    ///
    /// fn settings(app: &App) -> El {
    ///     let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(false);
    ///     let page = Fill { color: scheme.surface, ink: scheme.on_surface };
    ///     let ground = Ground::solid(&scheme, &app.glass, page);
    ///     let sounds = Switch::new("sounds", "Sounds", app.sounds)
    ///         .on_press(|app: &mut App| app.sounds = !app.sounds);
    ///     col().fill(page.color).child(sounds.on(&ground))
    /// }
    /// # let _ = settings(&App { glass: Stage::new(), sounds: true });
    /// ```
    pub fn solid(scheme: &'a Scheme, stage: &Stage, fill: Fill) -> Self {
        let glass = Glass::regular(fill.color, fill.ink);
        let mut ground = Self::new(scheme, stage, glass, &Live::new(glass.ink()));
        ground.env.strength = 0.0;
        // Glass would turn white or black with increased contrast. The page is the app's, and has
        // the colour it has: only the ink can do more.
        let mut look = glass.opaque(fill.color);
        if ground.env.increased_contrast {
            look.ink = colour::pole(look.tone);
        }
        ground.ink = Live::new(colour::decode(look.ink));
        ground.page = Some(look);
        ground
    }

    /// The ground that a piece of `glass` is, whose ink is `ink`: [`of`](Self::of) for a piece that
    /// is out of reach.
    pub fn new(scheme: &'a Scheme, stage: &Stage, glass: Glass, ink: &Live<Color>) -> Self {
        Self {
            scheme,
            stage: stage.clone(),
            env: stage.env(),
            glass,
            ink: ink.clone(),
            page: None,
            layers: OnceCell::new(),
            standing: false,
        }
    }

    /// The scheme everything on it is coloured from.
    pub fn scheme(&self) -> &'a Scheme {
        self.scheme
    }

    /// The glass itself.
    pub fn glass(&self) -> Glass {
        self.glass
    }

    /// The conditions it was made under.
    pub fn env(&self) -> &Env {
        &self.env
    }

    /// The ink for icons and words that stand on the bare glass. It follows changes of the glass.
    pub fn ink(&self) -> &Live<Color> {
        &self.ink
    }

    /// A quieter ink for second lines. It can be read on a [`fill`](Self::fill) and on a
    /// [`film`](Self::film) as well.
    pub fn quiet(&self) -> Color {
        let (quiet, _) = self.layers();
        colour::decode(quiet)
    }

    /// Material's state layer on glass, such as [`state::HOVER`]: `share` of the ink as a film that
    /// lets the glass through. It has as much of the tone in it as ink needs to be read there, a
    /// [`quiet`](Self::quiet) one too.
    pub fn film(&self, share: f32) -> Color {
        let (look, (quiet, _)) = (self.look(), self.layers());
        look.film(share, (quiet, look.floor), None).color()
    }

    /// An opaque surface with `share` of the ink in it, for what must not show what is under it.
    pub fn fill(&self, share: f32) -> Color {
        colour::decode(self.look().fill(share))
    }

    /// The full ink as it is now, for what cannot follow the glass, such as a focus ring.
    pub fn line(&self) -> Color {
        colour::decode(self.look().ink)
    }

    /// The surface under what is chosen, and the ink on it. With increased contrast it is the ink
    /// of the glass, and what stands on it has the tone. The ink has 4.5 to 1, for words.
    pub fn chosen(&self, role: Role) -> (Color, Color) {
        if self.env.increased_contrast {
            let look = self.look();
            return (colour::decode(look.ink), colour::decode(look.tone));
        }
        let fill = self.scheme.fill(role);
        // Below the usual contrast the scheme's own pair has as little as 3 to 1.
        let (under, ink) = (colour::encode(fill.color), colour::encode(fill.ink));
        if colour::contrast(under, ink) >= BODY_CONTRAST {
            return (fill.color, fill.ink);
        }
        let pole = colour::pole(under);
        let ink = (1..=100_u8)
            .map(|percent| colour::mix(ink, pole, f32::from(percent) / 100.0))
            .find(|ink| colour::contrast(under, *ink) >= BODY_CONTRAST);
        (fill.color, colour::decode(ink.unwrap_or(pole)))
    }

    /// `color` for a thing that lies on the bare glass and has to be seen there, such as the track
    /// of a slider: moved toward the ink until it has 3 to 1 over any backdrop, which is what a
    /// graphic needs. With increased contrast it is the ink.
    pub fn accent(&self, color: Color) -> Color {
        self.seen(color, SYMBOL_CONTRAST * LIGHT, 0.0)
    }

    fn layers(&self) -> (Encoded, [Film; 2]) {
        *self.layers.get_or_init(|| layers(&self.look()))
    }

    fn look(&self) -> Look {
        self.page
            .unwrap_or_else(|| Air::from(&self.env).look(&self.glass))
    }

    /// `color`, moved toward the ink of the glass until it has `floor` over any backdrop, and the
    /// `least` under the films of the pointer and of a press.
    fn seen(&self, color: Color, floor: f32, least: f32) -> Color {
        let look = self.look();
        if self.env.increased_contrast {
            return colour::decode(look.ink);
        }
        let (_, [hover, press]) = self.layers();
        let hovered = look.beneath(Some(hover));
        let held = hovered.map(|under| press.over(under));
        let under = hovered.iter().chain(held.as_flattened());
        let color = colour::encode(color);
        (0..=100_u8)
            .map(|percent| colour::mix(color, look.ink, f32::from(percent) / 100.0))
            .find(|color| {
                look.worst(*color) >= floor
                    && under
                        .clone()
                        .all(|under| colour::contrast(*under, *color) >= least)
            })
            .map_or(colour::decode(look.ink), colour::decode)
    }
}

/// For the parts of a control that lie on one another.
impl Ground<'_> {
    /// The stage that moves what is on it.
    pub(super) fn stage(&self) -> &Stage {
        &self.stage
    }

    /// The part of a track that a value has not reached. A graphic at most lies on it, so it lets
    /// more of the glass through than what carries words.
    pub(super) fn track(&self) -> Color {
        let look = self.look();
        look.film(TRACK, (look.ink, SYMBOL_CONTRAST), None).color()
    }

    /// The layer of the pointer.
    pub(super) fn hovered(&self) -> Color {
        let (_, [hover, _]) = self.layers();
        hover.color()
    }

    /// The layer of a press. It lies over that of the pointer, as in `Ripple.kt`, which draws both.
    pub(super) fn pressed(&self) -> Color {
        let (_, [_, press]) = self.layers();
        press.color()
    }

    /// The ground of a bar that stands if `standing`.
    pub(super) fn standing(mut self, standing: bool) -> Self {
        self.standing = standing;
        self
    }

    /// The accent for the words of a text button on a page or a dialog, where Material's own can be
    /// read. Glass has none.
    pub(super) fn text_button(&self) -> Option<Color> {
        let primary = self.scheme.primary;
        (self.page).map(|_| self.seen(primary, BODY_CONTRAST, SYMBOL_CONTRAST))
    }

    pub(super) fn stands(&self) -> bool {
        self.standing
    }

    /// `el` with changes that are there at once where nothing may travel. The app can ask for that
    /// on its own, and Rune only knows what the system asks for.
    pub(super) fn paced(&self, el: El) -> El {
        if self.env.reduced_motion {
            el.instant_changes()
        } else {
            el
        }
    }

    /// `el` that takes `scale` of its size while its control is held, unless nothing may travel.
    pub(super) fn squeezed(&self, el: El, [x, y]: [f32; 2]) -> El {
        if self.env.reduced_motion {
            el
        } else {
            el.group_press_scale_xy(x, y)
        }
    }

    /// `color` for a few words on the bare glass, moved like an [`accent`](Self::accent) until it
    /// is read well over any backdrop.
    pub(super) fn words(&self, color: Color) -> Color {
        self.seen(color, BODY_CONTRAST * READ_WELL, BODY_CONTRAST * LIGHT)
    }

    /// `ink` for a thing on `fill`, or black or white where it could not be seen there.
    pub(super) fn over(fill: Color, ink: Color) -> Color {
        let under = colour::encode(fill);
        if colour::contrast(under, colour::encode(ink)) >= SYMBOL_CONTRAST {
            ink
        } else {
            colour::decode(colour::pole(under))
        }
    }
}

/// The quiet ink, the film under the pointer, and that of a press over it.
fn layers(look: &Look) -> (Encoded, [Film; 2]) {
    let quiet = colour::encode(look.ink_at(QUIET, &[look.fill(state::PRESSED)]));
    let hover = look.film(state::HOVER, (quiet, look.floor), None);
    let press = look.film(state::PRESSED, (quiet, look.floor), Some(hover));
    (quiet, [hover, press])
}

/// What an accent has to spare for the light that lies on the glass as it is drawn.
const LIGHT: f32 = 1.04;

/// How far coloured words stay above the least contrast of text. They are few, and say what to do.
const READ_WELL: f32 = 1.25;

/// The share of the ink in the part of a track beyond the value.
const TRACK: f32 = 0.24;

/// Strength of the ink of second lines.
const QUIET: f32 = 0.75;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material3::{Seed, Style};

    /// Material keeps its accent apart from every surface, so nothing has to be moved there,
    /// however clear the glass of the window is.
    #[test]
    fn a_page_leaves_the_accent_as_it_is() {
        let stage = Stage::new();
        stage.set_env(Env {
            strength: 1.0,
            ..Env::default()
        });
        for style in Style::ALL {
            for seed in [0x0067_50a4, 0x00ff_e000, 0x0000_7a3d] {
                for dark in [false, true] {
                    let scheme = Seed::new(Color::srgb(seed)).style(style).scheme(dark);
                    let highest = scheme.surface_container_highest;
                    for color in [scheme.surface, scheme.surface_container_high, highest] {
                        let ink = scheme.on_surface;
                        let ground = Ground::solid(&scheme, &stage, Fill { color, ink });
                        let accent = ground.accent(scheme.primary);
                        assert_eq!(accent.hex(), scheme.primary.hex(), "{style:?} {dark}");
                        let words = ground.text_button().map(Color::hex);
                        assert_eq!(words, Some(scheme.primary.hex()), "{style:?} {dark}");
                    }
                }
            }
        }
    }

    #[test]
    fn an_accent_can_be_seen_over_anything_and_is_kept_where_it_can() {
        let mut kept = 0;
        for style in Style::ALL {
            for seed in [0x0067_50a4, 0x00ff_e000, 0x0000_7a3d, 0x00ff_ffff] {
                for dark in [false, true] {
                    let scheme = Seed::new(Color::srgb(seed)).style(style).scheme(dark);
                    for strength in [0.0, 0.5, 1.0] {
                        let stage = Stage::new();
                        let env = Env {
                            strength,
                            ..Env::default()
                        };
                        stage.set_env(env);
                        let glass = scheme.glass();
                        let ink = Live::new(glass.ink());
                        let ground = Ground::new(&scheme, &stage, glass, &ink);
                        let accent = ground.accent(scheme.primary);
                        let worst = Air::from(&env).look(&glass).worst(colour::encode(accent));
                        assert!(worst >= SYMBOL_CONTRAST - 2e-3, "{style:?} {dark}: {worst}");
                        kept += usize::from(accent.hex() == scheme.primary.hex());
                    }
                }
            }
        }
        assert!(kept > 60, "only {kept} accents are the scheme's own");
    }

    #[test]
    fn a_dot_that_could_not_be_seen_is_black_or_white() {
        let [white, black] = [Color::WHITE, Color::BLACK];
        let light = Color::srgb(0x00ee_eeee);
        for (fill, ink, seen) in [
            (white, light, black),
            (black, black, white),
            (white, black, black),
        ] {
            assert_eq!(Ground::over(fill, ink).hex(), seen.hex());
        }
    }
}
