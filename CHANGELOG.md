# Changelog

All notable changes to this project are written here. The format is that of [Keep a
Changelog](https://keepachangelog.com/en/1.1.0/), and versions will follow [Semantic
Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `components`: Material 3's components on glass. `Button`, `IconButton`, `Fab`, `FabMenu`,
  `Toolbar`, `NavigationBar`, `NavigationRail`, `Segments`, `Menu`, `Snackbar`, `Slider` and
  `Switch`, and `Ground` for controls that an app puts on a piece of its own, or on a solid page
  with `Ground::solid`.
- `Slider::fills`: a slider that takes the room its parent has.
- `RadioGroup` and `Checkbox`, on glass and on a page, with their words as a part of the target.
- `Badge`, a dot or a count on an icon, with `badge` on `NavigationBar`, `NavigationRail` and
  `IconButton`.
- `Dialog`: a question or a few settings, solid and over a scrim, as Material has it.
- `ButtonGroup`, whose buttons give way to the one that is pressed, `SplitButton`, `SearchBar` and
  `tooltip`.
- Menus with a check at what is chosen, a greatest height, and a way up. Any button can open one.
- `Slider::vertical`: a slider that stands. On a vertical toolbar it does so by itself.
- `Piece::adapts`: glass that turns light or dark with the page behind it, where the app does not
  know that page.
- `Button::adapts` and `IconButton::adapts`, which do the same for one button.
- `Selection::follows_direction`: a row of choices that begins at the right in an interface that runs
  from right to left.
- `Progress`: how far work is, or that it goes on, as a bar or a ring.
- `Selection::ring`: the colour of the focus ring around a choice.
- `Selection::target`: choices that answer a press over more than what is seen of them.
- `material3`: colour schemes from a seed colour by the rules of 2025, with six styles and a level
  of contrast (`Seed`, `Style`, `Scheme`), Material's colour space (`Hct`, `TonalPalette`), the type
  and shape scales, `MotionScheme`, `Elevation`, state layers and `WindowClass` with the width of
  its panes.
- Glass in the colours of a scheme: `Scheme::glass`, `glass_icon`, `glass_prominent`,
  `glass_icon_prominent`, and `Scheme::fill` for every colour role.
- `Env::film` and `Ground::film`: a state layer that lets the glass through and keeps what is written
  on it readable.
- `hard_scroll_edge`: an even end with a straight boundary, for text beside the glass, pinned heads
  and crowded bars.
- `Env::show_borders`: a thin line around every piece for people who want to see edges.
- `Env::reduced_bright_effects`: a press that does not flash, for people whom that disturbs.
- `shape::concentric`: the radius for a corner inside of another one.
- `Seed::system_contrast`: the scheme with high contrast where the person asked the system for more.
- `Glass::suited`: light or dark glass by the colour behind it, where the app knows that colour.
- Light under a press goes on into the pieces beside it.
- `scripts/check.sh`, which runs every check in one command, and `scripts/pictures.sh` with the
  example `figures`, which draws the pictures of the README.
- `SECURITY.md` and a form for issues.
- The examples `hello`, which is the quick start, and `notes`, a small app with Material in its page
  and glass above it.
- `DESIGN.md`: when to use glass, when Material, and what this crate chose where the two disagree.
- The example `bench`, which measures what glass adds to a frame.
- An overview of the inside in `ARCHITECTURE.md`, a guide in `CONTRIBUTING.md`, and
  `THIRD_PARTY_NOTICES.md`.

### Changed

- Glass was measured against Apple's own, from its films and pictures of 2025 and 2026, and follows
  it: how bright it is over every grey, how strong colours come through, how deep the rim is and how
  far it bends, where light runs along the edge, a dark line at the sides, and a fainter shadow.
- The shadow follows the page: faint on a plain one, deeper over words, without rings, and calm while
  the page scrolls.
- The light on a rim has the colour of its glass, and dark glass has a clean edge on bright pages.
- Liquid glass shows a faint sharp picture in a haze, as Apple's does since 2026. At full strength the
  picture is sharp.
- What Material lays thinly over a surface is now thin on glass too: the row under the pointer, a
  press, empty tracks, switches that are off and buttons that cannot be used. These were opaque plates
  that hid the glass.
- Regular glass has no coloured fringe, neither in its rim nor around letters. Clear glass keeps a
  faint one.
- A press, a parting and a joining are as quick as in Apple's film. Held glass leans after the finger
  and springs back once when it is let go. Menus close more softly.
- Pieces part and join on a neck that is seen, and wear their parent's colour until they part.
- The marker of a selection can be dragged, answers a finger at once, and shows the pointer.
- What is chosen can be told from its bar at every strength of the glass, light and dark. On dark
  glass it is another tone of the scheme's colour, because the scheme's own would be a hole there.
- Words on tonal glass are as strong as on plain glass, and buttons with a symbol have as much colour
  as buttons with words.
- Sliders, switches and checked lines of a menu that cannot be used have no colour of their own.
- Split buttons, the cross of a message and the ends of a bar with words are centred by eye.
- Bars, choices and a search bar become as narrow as their parent, and the tools of a toolbar scroll.
  `item_width` and `SearchBar::width` are now the most they take, and a message is as narrow too.
- `SearchBar`, `Slider` and `Menu` have a least width.
- A menu takes only the room of its button. It lies over what is near it, turns to where the window has
  room, and scrolls in a low window. `Menu::above` and `Menu::max_height` are needed less often.
- A switch can be dragged and thrown. The handle and the track of a slider move as one, also by key.
- A `checked` button has the secondary colour, on glass of its own as on a bar. The accent is for the
  one main action.
- With reduced motion a marker fades to its new choice.
- The rim reads the page less than half as often, and the first frames of a window, before there is a
  graphics card, are painted on all processors.
- `scroll_edge` fades the page along one long curve, as Apple's does, and no longer cuts it off before
  the bar. Give it a height of 40 points, the bar and the room behind it, and 0 for `beyond`.
- `Selection::follows_direction` also lays out what stands in a column in the direction of the window.
- The places of a `NavigationBar` and a `NavigationRail` are tabs for screen readers, not radio
  buttons. Tests that look them up by role have to follow. Standing bars and sliders say that they
  stand.
- Buttons without a fill have the accent on a page and in a dialog.
- Large glass on dense screens takes less work and up to 38 % less memory for textures.
- Frosted glass has an edge line on a light page.
- Drawing is lighter. Pixels that belong to another piece are left before the joins are worked out,
  each group has textures of about its own size, and the blur is left out where no pixel shows it.
  Sixteen moving pieces take a little over half the time on a software renderer.
- Glass painted without a graphics card takes a small part of the time it did, and glass at rest is
  not painted again.
- `warm` hands what it made to the first window, which had to make it once more.
- The work of a frame no longer grows with the square of the pieces and groups in a window.
- `GlassPass::trim_caches` keeps what the last frame used, unless it is asked for everything.
- The page under a symbol is shown at full resolution.
- The handle of a slider narrows with keyboard focus, sliders with steps show them, and the handle
  of a switch answers the pointer.
- Navigation bars, segments and split buttons follow the direction of the window by themselves.
  `right_to_left` is only for one that should differ.
- A menu that scrolls ends in the middle of a line, so that one sees there is more.
- A group that shows no glass no longer costs a copy of the window behind it.
- The compiler warns where an element of glass or of a component is thrown away.
- The licence field is `MIT AND Apache-2.0`, because the colour rules follow a library under the
  Apache License 2.0. Everything else stays MIT.
- The first page of the documentation is written for it. It was the README.

### Deprecated

- `SplitButton::right_to_left`, which had no effect: the button follows the direction of its window.

### Fixed

- Glass on a fading page that does not begin in the corner of the window is no longer cut off or
  shifted, and glass over a half-transparent page no longer too dark.
- Pressed glass lets go while the pointer is elsewhere, and a button that was disabled for a moment
  is lit again under the pointer.
- A press on glass beside its controls no longer reaches the page behind it. `inert` on what
  `Piece::el` returns lets it through.
- A marker is no longer held for good when a dialog takes the press away.
- A piece without room draws no line of glass.
- `Progress` goes on when an app begins again with a new `Stage`.
- The handle of a switch stays round while it shrinks.
- The ticks of a slider that is shorter than its width are in their places.
- A message that closes over a picture no longer turns into a flat grey plate on its way.
- Nearly square corners have no crease.
- A brighter page no longer makes glass darker. Dark glass was darkest over light grey pages, and
  light glass over dark grey ones, so a picture had its own negative in it.
- A large panel no longer has streaks in its rim, nor a seam where they ended.
- The least contrast holds in the pixels too, with dither and the light of the rim. White on clear
  glass came to 2.92 to 1 instead of 3.
- The marker of a `Selection` stays on its choice in an interface that runs from right to left.
- Lengths, places and strengths that are no numbers, lost drags and presses, and very long staggered
  rows no longer leave glass pressed or keep the window drawing.
- The rim of small pieces shows what is there, also farther away than the blur used to reach.
- A window whose layers have another format than itself no longer builds its pipelines in every
  frame.
- Groups of a view that runs without being drawn no longer add up.
- Which pieces of a crowded group are opaque follows the order they are written in.
- Three pieces that join no longer show a crease, and pieces that part no light line between them.
- Glass at the edge of its group or window no longer smears the page in its rim.
- A menu that opens or closes shows no grey fog, and a snackbar that closes leaves no line beside
  its bar.
- Long labels are cut with an ellipsis, and a disabled button gives its colour up.
- A long menu opens at the line that has the focus.
- The focus ring of a navigation bar and of segments can be seen on dark glass.
- Two groups of a window can use the same keys. The ring, the marker and the keyboard went to both,
  or to the wrong one.
- Words on a marker, and quiet words on a solid page, have their contrast at every level of it.
- Without a graphics card a button keeps all of its glass while a piece goes home into it, and a
  press has its light.
- The focus ring of a button on a bar is wide enough where borders are shown.
- A slider on a vertical toolbar no longer reaches out of it.
- A slider answers ranges, steps and values that do not fit each other.
- A finger can scroll a page that has a slider under it.
- A piece that turns with the page comes back in the glass for the page that is there now.
- `FabMenu` takes the keyboard when a key opens it, gives it back when it closes, and is hidden from
  screen readers while it is closed.
- For screen readers a `Menu` has the name of its button and no longer sits in a dialog without a
  name, and navigation bars and rails name their landmark.
- A colour channel that is no number counts as 0, and so does the room beyond the bar of a
  `scroll_edge`.
- The glass shader no longer declares a name twice in one scope, which strict compilers refuse.

## [0.1.0] - 2026-12-24

The first version: regular, icon and clear glass, one strength from solid to clear, groups whose
pieces join and part, menus, a sliding selection, soft scroll edges, answers to the system's
settings, and glass without a graphics card.

[Unreleased]: https://github.com/yappologistic/rusty-glass/compare/4b0d46e...HEAD
[0.1.0]: https://github.com/yappologistic/rusty-glass/commit/4b0d46e
