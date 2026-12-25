//! One of a few choices, side by side.

use std::fmt;

use rune::{El, Icon, Tx};

use super::{Ground, TARGET};
use crate::material3::{Role, Scheme, state, type_scale};
use crate::piece::length;
use crate::{Group, Selection};

/// `ConnectedButtonGroupSmallTokens.kt`, `ContainerHeight`.
const HEIGHT: f32 = 40.0;
/// `ButtonSmallTokens.kt`: `IconSize` and `IconLabelSpace`.
const ICON: f32 = 20.0;
const GAP: f32 = 8.0;
/// The least room beside the words of a choice.
const ENDS: f32 = 8.0;

struct Segment {
    icon: Option<&'static Icon>,
    label: String,
}

/// Two to five choices of which one is in force, for what is shown and how: Material's connected
/// button group (`ConnectedButtonGroupSmallTokens.kt`).
///
/// Material draws buttons with 2 points between them. As glass those would run together, so the
/// group is one piece, and the choice is a solid marker with round ends that glides over it. The
/// marker has the colour of a tonal button that is on.
///
/// ```
/// use rune::{Color, El, row};
/// use rusty_glass::Stage;
/// use rusty_glass::components::Segments;
/// use rusty_glass::material3::Seed;
///
/// struct Calendar { glass: Stage, span: usize }
///
/// fn spans(calendar: &Calendar) -> El {
///     let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(false);
///     let mut group = calendar.glass.group("spans");
///     let spans = Segments::new(&scheme, "span", "Span", calendar.span)
///         .item("Day")
///         .item("Week")
///         .item("Month")
///         .on_choose(&mut group, |calendar: &mut Calendar, span, _| calendar.span = span);
///     group.el(row().child(spans))
/// }
/// # let _ = spans(&Calendar { glass: Stage::new(), span: 1 });
/// ```
pub struct Segments<'a> {
    scheme: &'a Scheme,
    key: String,
    label: String,
    selected: usize,
    item_width: f32,
    backward: bool,
    items: Vec<Segment>,
}

impl fmt::Debug for Segments<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Segments")
            .field("key", &self.key)
            .field("selected", &self.selected)
            .field("items", &self.items.len())
            .finish_non_exhaustive()
    }
}

impl<'a> Segments<'a> {
    /// No choices yet, `selected` counted from 0, and `label` for screen readers.
    pub fn new(scheme: &'a Scheme, key: &str, label: impl Into<String>, selected: usize) -> Self {
        Self {
            scheme,
            key: key.to_owned(),
            label: label.into(),
            selected,
            item_width: 96.0,
            backward: false,
            items: Vec::new(),
        }
    }

    /// Adds a choice that says `label`.
    #[must_use]
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(Segment {
            icon: None,
            label: label.into(),
        });
        self
    }

    /// Adds a choice with an icon before its words.
    #[must_use]
    pub fn icon_item(mut self, icon: &'static Icon, label: impl Into<String>) -> Self {
        self.items.push(Segment {
            icon: Some(icon),
            label: label.into(),
        });
        self
    }

    /// How wide each choice is, in points: 96 without this.
    #[must_use]
    pub fn item_width(mut self, points: f32) -> Self {
        self.item_width = length(points).max(TARGET);
        self
    }

    /// The first choice is at the right, for a window that is read from there. Say so where the
    /// view sets [`El::dir`]: Rune knows the direction only when it lays the view out, and a view
    /// that is being built cannot ask for it. Everything else in this module turns by itself.
    #[must_use]
    pub fn right_to_left(mut self, backward: bool) -> Self {
        self.backward = backward;
        self
    }

    /// The group as one piece of glass in `group`. `choose` is told which choice was pressed.
    #[must_use = "an element is there only where the view lays it out"]
    pub fn on_choose<S: 'static>(
        self,
        group: &mut Group,
        choose: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> El {
        let (count, backward) = (self.items.len(), self.backward);
        let turn = move |index: usize| {
            if backward {
                count.saturating_sub(index + 1)
            } else {
                index
            }
        };
        #[expect(clippy::cast_precision_loss, reason = "a handful of choices")]
        let width = self.item_width * count as f32 + (TARGET - HEIGHT);
        let glass = self.scheme.glass();
        let (stage, known) = (group.stage().clone(), group.scoped(&self.key));
        let piece = group.piece(&self.key, glass).size(width, TARGET).pill();
        let ground = Ground::new(self.scheme, &stage, glass, &piece.ink());
        let (fill, ink) = ground.chosen(Role::Secondary);
        let selected = Some(self.selected).filter(|index| *index < count).map(turn);
        let mut marks = Selection::new(&stage, &self.key, selected, ground.ink())
            .known_as(known)
            .label(self.label)
            .thickness(HEIGHT)
            .target(TARGET)
            .marker(fill, ink)
            .hover(ground.fill(state::HOVER))
            .ring(ground.line());
        let mut items = self.items;
        if backward {
            items.reverse();
        }
        for item in items {
            let name = item.label.clone();
            // The round ends of the marker take their share.
            let room = self.item_width - 2.0 * ENDS;
            marks = marks.cell(self.item_width, item.label, move |ink| {
                rune::row()
                    .max_w(room)
                    .items_center()
                    .gap(GAP)
                    .children(
                        item.icon
                            .map(|icon| rune::icon(icon, ICON).live_text_color(ink)),
                    )
                    .child(
                        rune::text(name.clone())
                            .font(type_scale::LABEL_LARGE)
                            .truncate()
                            .shrink()
                            .live_text_color(ink),
                    )
            });
        }
        let marks = marks.on_choose(move |state: &mut S, index, tx| choose(state, turn(index), tx));
        piece.child(marks).el()
    }
}
