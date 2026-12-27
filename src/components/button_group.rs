//! Buttons that belong together.

use std::fmt;

use rune::El;

use super::{Button, IconButton, Size, TARGET};
use crate::Group;

/// Points between two buttons, which Material Web has for every size (`between-space` in
/// `_md-comp-button-group-standard-xsmall.scss` and its four siblings,
/// <https://github.com/material-components/material-web/tree/main/tokens/versions/latest/sass>) and
/// Compose for the small one (`StandardButtonGroupSmallTokens.kt`).
const fn between(size: Size) -> f32 {
    match size {
        Size::ExtraSmall => 18.0,
        Size::Small => 12.0,
        Size::Medium | Size::Large | Size::ExtraLarge => 8.0,
    }
}

enum Item<'a> {
    Icon(IconButton<'a>),
    Words(Button<'a>),
}

/// Buttons of glass side by side (`StandardButtonGroupSmallTokens.kt`). The one that is pressed
/// grows, and its neighbours make room for it.
///
/// All have one size, and as much room between them as Material gives that size. The movement is
/// that of the glass itself: see [`Piece::on_press`](crate::Piece::on_press). Material makes the
/// pressed button 15 percent wider; glass grows on both axes, by 12 percent and by no more than 8
/// points at a side.
///
/// For choices of which one is in force there is [`Segments`](super::Segments).
///
/// ```
/// use rune::{Color, El, Icon, row};
/// use rusty_glass::Stage;
/// use rusty_glass::components::{Button, ButtonGroup, IconButton, Size};
/// use rusty_glass::material3::{Role, Seed};
///
/// static SAVE: Icon = Icon { name: "save", view: 24.0, body: "<path d='M6 4h12v16l-6-4-6 4z'/>" };
///
/// struct Article { glass: Stage, saved: bool }
///
/// fn actions(article: &Article) -> El {
///     let scheme = Seed::new(Color::srgb(0x0067_50a4)).scheme(false);
///     let mut group = article.glass.group("actions");
///     let read = Button::new(&scheme, "read", "Read").color(Role::Primary)
///         .on_press(|_: &mut Article| {});
///     let save = IconButton::new(&scheme, "save", &SAVE, "Save").checked(article.saved)
///         .on_press(|article: &mut Article| article.saved = !article.saved);
///     let actions = ButtonGroup::new("Article")
///         .size(Size::Medium)
///         .button(read)
///         .item(save)
///         .el(&mut group);
///     group.el(row().child(actions))
/// }
/// # let _ = actions(&Article { glass: Stage::new(), saved: true });
/// ```
pub struct ButtonGroup<'a> {
    label: String,
    size: Size,
    items: Vec<Item<'a>>,
}

impl fmt::Debug for ButtonGroup<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ButtonGroup")
            .field("label", &self.label)
            .field("size", &self.size)
            .field("items", &self.items.len())
            .finish_non_exhaustive()
    }
}

impl<'a> ButtonGroup<'a> {
    /// No buttons yet. `label` is the name of the group for screen readers.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            size: Size::default(),
            items: Vec::new(),
        }
    }

    /// How large all of them are.
    #[must_use]
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Adds a button with a symbol.
    #[must_use]
    pub fn item(mut self, button: IconButton<'a>) -> Self {
        self.items.push(Item::Icon(button));
        self
    }

    /// Adds a button with words.
    #[must_use]
    pub fn button(mut self, button: Button<'a>) -> Self {
        self.items.push(Item::Words(button));
        self
    }

    /// The buttons, each a piece of glass in `group`.
    #[must_use = "an element is there only where the view lays it out"]
    pub fn el(self, group: &mut Group) -> El {
        let size = self.size;
        let mut row = rune::row()
            .items_center()
            .role("group")
            .label(self.label)
            .shrink();
        // The room of a target around a narrow button is a part of what stands between two.
        let mut before = None;
        for item in self.items {
            let (room, button) = match item {
                Item::Icon(button) => {
                    let button = button.size(size);
                    let room = (TARGET - button.across()).max(0.0) * 0.5;
                    (room, button.el(group))
                }
                Item::Words(button) => (0.0, button.size(size).el(group)),
            };
            let gap = before.map_or(0.0, |before: f32| (between(size) - before - room).max(0.0));
            before = Some(room);
            row = row.child(rune::row().shrink().pl(gap).child(button));
        }
        row
    }
}
