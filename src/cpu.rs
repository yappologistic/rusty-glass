//! Glass for a window that has no graphics card yet.
//!
//! Rune can open a window before it has a device, and paints the first frames itself. With glass
//! that it could not paint it would wait: for the driver, the device and every pipeline, which with
//! a cold driver cache takes seconds. So glass is painted here as well, as it looks over a page
//! that has little to bend: everything but the lens and the blur, over the picture as it lies
//! there. A test holds that over a plain page nobody can tell this picture from the one the card
//! draws a moment later.
//!
//! The formulas are those of `glass.wgsl`, where they are explained. Everything is in encoded
//! values, which is what such a window is made of.

use rune::compose::{CpuBackdrop, CpuEffectSite};

use crate::colour::{self, Encoded};
use crate::render::{BLEED, Draw, MAX_PIECES, Shape, Style};
use crate::shape::{self, Body, Field};

const WEIGHTS: Encoded = [0.2126, 0.7152, 0.0722];
/// Toward the light, above and to the left.
const LIGHT: [f32; 2] = [-0.552_4, -0.833_6];

fn grey(e: Encoded) -> f32 {
    e.iter().zip(WEIGHTS).map(|(v, w)| v * w).sum()
}

fn smoothstep(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Side of the squares in which a group is painted. Which pieces can matter is found once for all
/// pixels of one: a distance changes by no more than the way between two points.
const TILE: u32 = 8;
/// From the centre of its first pixel to its middle, on both axes.
const TILE_HALF: f32 = 3.5;
/// From its middle to the centre of the pixel in a corner, rounded up.
const TILE_RADIUS: f32 = 4.95;
/// Points by which a piece may be farther away than the nearest one and still have a say in the
/// shadow, `NEAR` in the shader.
const NEAR: f32 = 10.0;
/// The longest way that a shadow falls down, in points.
const DROP: f32 = 8.0;

/// Paints the group at `site`.
pub(crate) fn paint(site: &mut CpuEffectSite<'_>, draw: &Draw) {
    let [left, top, width, height] = site.scissor;
    let wide = width as usize;
    let Some(backdrop) = site.backdrop.filter(|_| wide > 0) else {
        return;
    };
    let shapes = draw.shapes.iter().take(MAX_PIECES).enumerate();
    let looks: Vec<Look<'_>> = shapes
        .map(|shape| Look::new(shape, draw.style, site.scale))
        .collect();
    let reach = looks.iter().fold(0.0_f32, |most, l| most.max(l.body.reach));
    let decoded = colour::decoded();
    let mut colours = vec![[0.0; 4]; wide * TILE as usize];
    for from in (top..top + height).step_by(TILE as usize) {
        let group = Group {
            looks: &looks,
            reach,
            decoded: &decoded,
            backdrop,
            site,
        };
        colours.fill([0.0; 4]);
        group.band(from, &mut colours);
        for (y, line) in (from..top + height).zip(colours.chunks_exact(wide)) {
            for (x, colour) in (left..).zip(line) {
                if *colour != [0.0; 4] {
                    site.target.blend_over_rgba(x, y, *colour);
                }
            }
        }
    }
}

/// A group and what lies behind it.
struct Group<'a> {
    looks: &'a [Look<'a>],
    /// The longest reach of a piece.
    reach: f32,
    /// Every value of eight bits as light.
    decoded: &'a [f32; 256],
    backdrop: CpuBackdrop<'a>,
    site: &'a CpuEffectSite<'a>,
}

impl Group<'_> {
    /// Centre of a pixel in the window.
    fn place(&self, x: u32, y: u32) -> [f32; 2] {
        let [left, top] = self.site.origin;
        [centre(x) + left, centre(y) + top]
    }

    /// The premultiplied colours of the glass in the lines from `top` on, which are a row of tiles.
    fn band(&self, top: u32, colours: &mut [[f32; 4]]) {
        let [left, first, width, height] = self.site.scissor;
        let (right, bottom) = (left + width, first + height);
        let mut bodies = [Body::default(); MAX_PIECES];
        // The last colour of each line goes on into the next tile.
        let mut lines: [Line; TILE as usize] = Default::default();
        for from in (left..right).step_by(TILE as usize) {
            let corner = self.place(from, top);
            let Some(tile) = Tile::new(corner, self.looks, self.reach, self.site.scale) else {
                continue;
            };
            let clipped = !clear_of_clip(self.site, corner);
            let pixels = from..right.min(from + TILE);
            let rows = colours.chunks_exact_mut(width as usize);
            for ((y, colours), line) in (top..bottom).zip(rows).zip(&mut lines) {
                let ends = [self.place(from, y), self.place(pixels.end - 1, y)];
                let mut row = tile.row(ends, &mut bodies);
                let colours = colours.iter_mut().skip((from - left) as usize);
                for (x, colour) in pixels.clone().zip(colours) {
                    if let Some(found) = self.pixel([x, y], &mut row, line, clipped) {
                        *colour = found;
                    }
                }
            }
        }
    }

    /// `None` where there is nothing to be seen.
    fn pixel(
        &self,
        [x, y]: [u32; 2],
        row: &mut Row<'_, '_>,
        line: &mut Line,
        clipped: bool,
    ) -> Option<[f32; 4]> {
        let p = self.place(x, y);
        let (field, look) = row.field(p)?;
        if field.distance > BLEED * self.site.scale {
            return None;
        }
        let clip = if clipped {
            self.site.clip_alpha(p)
        } else {
            1.0
        };
        let under = self.backdrop.get_bgra(x, y).filter(|_| clip > 0.0)?;
        // Glass shows what is behind it, and where nothing is it is not to be seen.
        let [.., there] = under;
        if there == 0 {
            return None;
        }
        line.page.see(under, self.decoded);
        let mut paint = line.pixel(field, look);
        let cover = (0.5 - field.distance).clamp(0.0, 1.0);
        if cover < 1.0 {
            paint = paint.map(|v| v * cover);
            paint[3] += (1.0 - paint[3]) * row.shade(p, field) * line.page.thin;
        }
        let there = clip * line.page.there;
        if there < 1.0 {
            paint = paint.map(|v| v * there);
        }
        Some(paint)
    }
}

/// Whether nothing is cut off from the tile whose first pixel has its centre at `from`.
fn clear_of_clip(site: &CpuEffectSite<'_>, [x, y]: [f32; 2]) -> bool {
    let [left, top, right, bottom] = site.instance.clip;
    let far = 2.0 * TILE_HALF + 0.5;
    site.instance.fade == [0; 4]
        && x - left >= 0.5
        && y - top >= 0.5
        && right - x >= far
        && bottom - y >= far
}

/// One line of pixels in a tile.
struct Row<'t, 'a> {
    tile: &'t Tile<'a>,
    /// The outline, where it is the same all along: beside or in a straight side of one piece.
    level: Option<(Field, &'a Look<'a>)>,
    /// The shadow where that is the same too.
    even: Option<f32>,
    /// Room for those that can join.
    bodies: &'t mut [Body; MAX_PIECES],
}

impl<'a> Row<'_, 'a> {
    /// The outline at `p`, and the piece that is nearest to it.
    fn field(&mut self, p: [f32; 2]) -> Option<(Field, &'a Look<'a>)> {
        if self.level.is_some() {
            return self.level;
        }
        if let Some(look) = self.tile.near.only() {
            return Some((look.body.field(p), look));
        }
        let (first, look, joins) = self.nearest(p)?;
        if joins == 0 {
            return Some((first, look));
        }
        Some((shape::joined(p, self.bodies.get(..joins)?)?, look))
    }

    /// The nearest piece and its outline alone, and how many of `bodies` have to be joined there. 0
    /// where none fill anything.
    fn nearest(&mut self, p: [f32; 2]) -> Option<(Field, &'a Look<'a>, usize)> {
        let mut away = [0.0; MAX_PIECES];
        let mut found: Option<(Field, &Look<'_>)> = None;
        let mut second = f32::MAX;
        for (away, look) in away.iter_mut().zip(self.tile.near.iter()) {
            let field = look.body.field(p);
            *away = field.distance;
            let least = found.map_or(f32::MAX, |(first, _)| first.distance);
            if field.distance < least {
                second = least;
                found = Some((field, look));
            } else {
                second = second.min(field.distance);
            }
        }
        let (first, look) = found?;
        let least = first.distance;
        let reach = self.tile.reach;
        if reach < 0.5 || second - least >= reach {
            return Some((first, look, 0));
        }
        // Of all pairs only those that fill something have to be looked at closely, and they are
        // few.
        let mut fills = [false; MAX_PIECES];
        let near = || self.tile.near.iter().zip(away).enumerate();
        for (i, (one, a)) in near().filter(|(_, (_, a))| *a < least + reach) {
            for (j, (other, b)) in near().skip(i + 1) {
                if joins(p, least, (&one.body, a), (&other.body, b)) {
                    for index in [i, j] {
                        if let Some(fills) = fills.get_mut(index) {
                            *fills = true;
                        }
                    }
                }
            }
        }
        if !fills.contains(&true) {
            return Some((first, look, 0));
        }
        let mut count = 0;
        for ((piece, a), fills) in self.tile.near.iter().zip(away).zip(fills) {
            if (fills || a <= least)
                && let Some(slot) = self.bodies.get_mut(count)
            {
                *slot = piece.body;
                count += 1;
            }
        }
        Some((first, look, count))
    }

    fn shade(&self, p: [f32; 2], field: Field) -> f32 {
        self.even.unwrap_or_else(|| self.tile.shade(p, field))
    }
}

/// Whether two pieces, `a` and `b` away, can fill anything at `p` that is less than `least` away. A
/// join fills a third of its reach at most and less the less even they are, and it stays inside of
/// the hull of the two, and so inside of the box around it: along a straight side that both share
/// there is nothing to fill, and that is most of what lies between two pieces.
fn joins(p: [f32; 2], least: f32, (one, a): (&Body, f32), (other, b): (&Body, f32)) -> bool {
    let reach = one.reach.max(other.reach);
    let near = reach - (a - b).abs();
    if near <= 0.0 || a.min(b) - 0.34 * near >= least {
        return false;
    }
    let sides = |body: &Body| {
        let [x, y] = [p[0] - body.centre[0], p[1] - body.centre[1]];
        let [w, h] = body.half;
        [x - w, -x - w, y - h, -y - h]
    };
    let both = sides(one).into_iter().zip(sides(other));
    both.map(|(a, b)| a.min(b)).fold(f32::MIN, f32::max) < least - 1e-3
}

/// What the pixels of one tile have to look at.
struct Tile<'a> {
    /// Those that can be nearest or join, back to front.
    near: Few<'a>,
    /// Those that have a say in the shadow. None where the tile is all glass.
    cast: Few<'a>,
    /// The longest reach in the group.
    reach: f32,
    k: f32,
    shadow: f32,
}

/// Some pieces of a group, without memory of their own.
struct Few<'a> {
    pieces: [Option<&'a Look<'a>>; MAX_PIECES],
    count: usize,
}

impl<'a> Few<'a> {
    fn of(pieces: impl Iterator<Item = &'a Look<'a>>) -> Self {
        let mut few = Self {
            pieces: [None; MAX_PIECES],
            count: 0,
        };
        for (slot, piece) in few.pieces.iter_mut().zip(pieces) {
            *slot = Some(piece);
            few.count += 1;
        }
        few
    }

    /// The one that is there, if there is one alone.
    fn only(&self) -> Option<&'a Look<'a>> {
        let [first, ..] = self.pieces;
        first.filter(|_| self.count == 1)
    }

    fn iter(&self) -> impl Iterator<Item = &'a Look<'a>> {
        self.pieces.iter().take(self.count).flatten().copied()
    }
}

impl<'a> Tile<'a> {
    /// `from` is the centre of the first pixel. `None` where nothing is painted.
    fn new(from: [f32; 2], looks: &'a [Look<'a>], reach: f32, k: f32) -> Option<Self> {
        let middle = from.map(|v| v + TILE_HALF);
        let mut away = [f32::MAX; MAX_PIECES];
        let mut least = f32::MAX;
        for (away, look) in away.iter_mut().zip(looks) {
            *away = look.body.field(middle).distance;
            least = least.min(*away);
        }
        // All that the joins of a group can add to its outline.
        let joins = if looks.len() > 1 { 1.2 * reach } else { 0.0 };
        if least - TILE_RADIUS - joins > BLEED * k {
            return None;
        }
        // Of the pieces, those that some pixel has within `more` of its nearest one.
        let within = |more: f32| {
            let near = looks.iter().zip(away);
            Few::of(
                near.filter(move |(_, away)| *away <= least + 2.0 * TILE_RADIUS + more)
                    .map(|(look, _)| look),
            )
        };
        let whole = least + TILE_RADIUS < -0.5;
        Some(Self {
            near: within(reach),
            cast: within(if whole {
                f32::MIN
            } else {
                (2.0 * DROP).max(NEAR) * k
            }),
            reach,
            k,
            shadow: looks.first()?.style.shadow,
        })
    }

    /// The line of pixels from `first` to `last`.
    fn row<'t>(
        &'t self,
        [first, last]: [[f32; 2]; 2],
        bodies: &'t mut [Body; MAX_PIECES],
    ) -> Row<'t, 'a> {
        let level = self.near.only().and_then(|look| {
            let field = look.body.field(first);
            (field == look.body.field(last)).then_some((field, look))
        });
        let even = level.and_then(|(field, _)| {
            self.cast.only()?;
            let shade = self.shade(first, field);
            (shade.to_bits() == self.shade(last, field).to_bits()).then_some(shade)
        });
        Row {
            tile: self,
            level,
            even,
            bodies,
        }
    }

    /// How much light the shadow takes at `p` from a white page.
    fn shade(&self, p: [f32; 2], field: Field) -> f32 {
        let k = self.k;
        let mut away = [0.0; MAX_PIECES];
        let mut least = f32::MAX;
        for (away, look) in away.iter_mut().zip(self.cast.iter()) {
            *away = look.body.field(p).distance;
            least = least.min(*away);
        }
        // How strong it is, and how high the piece lies that casts it: of the pieces that are about
        // as near.
        let (mut cast, mut high) = (0.0_f32, 0.0_f32);
        for (away, look) in away.into_iter().zip(self.cast.iter()) {
            let near = (1.0 - (away - least) / (NEAR * k)).clamp(0.0, 1.0);
            cast = cast.max(near * look.presence);
            high = high.max(near * look.high);
        }
        let down = lerp(5.0, DROP, high) * k;
        let below = self
            .cast
            .iter()
            .map(|look| look.body.field([p[0], p[1] - down]).distance)
            .fold(f32::MAX, f32::min);
        let bleed = BLEED * k;
        let shade = lerp(0.15, 0.20, high) / (1.0 + (below / (lerp(4.6, 7.0, high) * k)).exp())
            + 0.10 * fall(field.distance.max(0.0) / (1.3 * k));
        shade * cast * self.shadow * (1.0 - smoothstep(bleed * 0.6, bleed, field.distance))
    }
}

/// `exp(-x)`, and nothing where it is too little to be seen.
fn fall(x: f32) -> f32 {
    if x < 9.0 { (-x).exp() } else { 0.0 }
}

/// A pixel of the picture under the glass.
#[derive(Default)]
struct Page {
    bytes: [u8; 4],
    colour: Encoded,
    /// Luminance.
    bright: f32,
    /// How much more shadow it takes to see one here than on white.
    thin: f32,
    /// How much of anything is there.
    there: f32,
}

impl Page {
    /// Neighbours are often of one colour. `decoded` is every value of eight bits as light.
    fn see(&mut self, bytes: [u8; 4], decoded: &[f32; 256]) {
        if self.bytes == bytes {
            return;
        }
        let [b, g, r, there] = bytes;
        let whole = f32::from(there);
        self.bytes = bytes;
        self.there = whole / 255.0;
        self.colour = [r, g, b].map(|v| f32::from(v) / whole);
        self.bright = if there == u8::MAX {
            grey([r, g, b].map(|v| decoded.get(usize::from(v)).copied().unwrap_or(0.0)))
        } else {
            colour::luminance(self.colour)
        };
        self.thin = lerp(1.7, 1.0, self.bright.sqrt());
    }
}

/// What the last pixel of a line was. Along a straight edge the next one has the same place in the
/// glass, and over an even page the same colour.
#[derive(Default)]
struct Line {
    page: Page,
    place: Option<([u32; 3], usize)>,
    edge: Edge,
    under: [u8; 4],
    colour: Encoded,
}

impl Line {
    /// The premultiplied colour of the glass at a place that it covers all of.
    fn pixel(&mut self, field: Field, look: &Look<'_>) -> [f32; 4] {
        if field.distance >= 0.5 {
            return [0.0; 4];
        }
        let [x, y] = field.normal.map(f32::to_bits);
        let place = Some(([field.distance.to_bits(), x, y], look.index));
        if self.place != place || self.under != self.page.bytes {
            if self.place != place {
                self.place = place;
                self.edge = look.edge(field);
            }
            self.under = self.page.bytes;
            self.colour = look.over(&self.page, &self.edge);
        }
        let [r, g, b] = self.colour;
        [r, g, b, 1.0].map(|v| v * look.strength)
    }
}

/// One piece, with all that is the same for each of its pixels.
struct Look<'a> {
    index: usize,
    shape: &'a Shape,
    style: Style,
    k: f32,
    body: Body,
    /// From 0 to 1, and past it.
    liquid: f32,
    beyond: f32,
    presence: f32,
    /// Alpha of the glass while it comes.
    strength: f32,
    /// Half of the shorter side.
    half: f32,
    /// Depth of the rim.
    depth: f32,
    round: f32,
    /// Luminance of the tone, about.
    pale: f32,
    /// How high it lies.
    high: f32,
}

/// What the place of a pixel in the glass does to it, whatever is behind.
#[derive(Clone, Copy, Default)]
struct Edge {
    /// How open the material is at the shoulder.
    brim: f32,
    /// How deep in the pool.
    pool: f32,
    /// Light along the edge.
    line: f32,
    /// Shade on the shoulder, and on the side where light enters.
    shoulder: f32,
    entry: f32,
    /// Light that is gathered where it leaves.
    gather: f32,
    /// The thin line on a bright page.
    fine: f32,
    facing: f32,
    border: f32,
}

impl<'a> Look<'a> {
    fn new((index, shape): (usize, &'a Shape), style: Style, k: f32) -> Self {
        let [x, y, w, h] = shape.rect;
        let [tr, tg, tb, _] = shape.tone;
        let [reach, presence, ..] = shape.fx;
        let half = w.min(h);
        Self {
            index,
            shape,
            style,
            k,
            body: Body {
                centre: [x, y],
                half: [w, h],
                radii: shape.radii,
                reach,
            },
            liquid: style.liquid.min(1.0),
            beyond: (style.liquid - 1.0).max(0.0),
            presence,
            strength: smoothstep(0.0, 0.3, presence),
            half,
            depth: shoulder(half, shape.radii, style.liquid, k),
            round: shape.radii.iter().fold(half, |least, r| least.min(*r)),
            pale: grey([tr, tg, tb]),
            high: smoothstep(40.0, 68.0, half / k),
        }
    }

    fn edge(&self, field: Field) -> Edge {
        let (k, liquid, pale) = (self.k, self.liquid, self.pale);
        let [.., clear] = self.shape.fx;
        let [_, rim, ..] = self.shape.more;
        let inside = (-field.distance).max(0.0);
        let brim = inside / (self.depth * (1.0 - 0.3 * liquid - 0.1 * self.beyond));
        let brim = (1.0 - brim).clamp(0.0, 1.0);

        let [nx, ny] = field.normal;
        let facing = (nx * LIGHT[0] + ny * LIGHT[1]) / nx.hypot(ny).max(0.5);
        let least = lerp(0.16, lerp(0.06, 0.24, pale), liquid);
        let lobe = least + (1.0 - least) * facing * facing * if facing > 0.0 { 1.0 } else { 0.72 };
        let wide = lerp(4.0, lerp(1.8, 3.0, pale), liquid);
        let fall = |width: f32| fall(inside / (width * k));
        let line = fall(lerp(0.9, 1.0, liquid)) * lerp(0.66, 1.25, liquid)
            + fall(wide) * lerp(0.15, 0.30, liquid);
        let gleam = self.style.rim * self.presence;
        let shoulder = (fall(6.0) - fall(1.2)) * (0.35 + 0.65 * lobe);
        let dome = (1.0 - inside / (0.5 * self.half).min(self.round.max(1.0))).clamp(0.0, 1.0);
        let lit_side = facing * dome * liquid * gleam;
        let gather = if lit_side < 0.0 {
            (-lit_side).powf(lerp(3.0, 1.5, pale)) * lerp(0.13, 0.45, pale)
        } else {
            0.0
        };
        let edge = (inside - 0.4 * k) / (0.7 * k);
        let border = self.style.border;
        Edge {
            brim: lerp(0.34, 0.5, liquid) * brim * brim * self.style.lens * (1.0 - clear),
            pool: smoothstep(0.0, 0.6, inside / self.half),
            line: line * lobe * gleam * rim,
            shoulder: lerp(0.03, 0.13, pale) * shoulder * gleam * (1.0 - 0.6 * liquid),
            entry: lit_side.max(0.0) * dome * lerp(0.10, 0.12, pale),
            gather,
            fine: self::fall(edge * edge) * pale * lerp(0.6, 1.0, liquid) * gleam,
            facing,
            border: if border > 0.0 {
                (border * k - inside + 0.5).clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    }

    /// Colour of the material over a page.
    fn over(&self, page: &Page, edge: &Edge) -> Encoded {
        let (under, bright, liquid, pale) = (page.colour, page.bright, self.liquid, self.pale);
        let [tr, tg, tb, density] = self.shape.tone;
        let [ir, ig, ib, lift] = self.shape.ink;
        let [.., clear] = self.shape.fx;
        let [side, _, _, pool] = self.shape.more;
        let chroma = self.shape.touch[3];
        let drowned = bright * (1.0 - pale);
        let against = drowned.max((1.0 - bright) * pale);

        let level = grey(under);
        let mut e = strengthen(under, level, lerp(1.0, chroma, self.presence), liquid);
        let dim = 1.0 - 0.36 * clear * smoothstep(0.3, 1.0, level);
        let open = (1.0 - edge.brim * (1.0 - lerp(0.6, 0.92, liquid) * against)) * self.presence;
        let apart = opposed(bright, side) * (1.0 - clear);
        let pool = pool * lerp(edge.pool, 1.0, apart);
        let dense = 1.0 - (1.0 - (density + pool).min(1.0)) * (1.0 - OPPOSED * apart);
        let before = e.map(|v| v * dim);
        e = squeeze(before, side, lift * open, liquid);
        e = amber(e, before, side, liquid);
        e = colour::mix(e, [tr, tg, tb], dense * open);

        let caught = lerp(lerp(0.55, 0.95, liquid), 1.3, level);
        let light = edge.line * caught * (1.0 - lerp(0.75, 0.45, liquid) * drowned);
        let shade = edge.shoulder * caught + edge.entry;
        e = e.map(|v| (v - shade).max(0.0));
        e = colour::mix(e, [1.0; 3], edge.gather * (1.0 - 0.6 * drowned));
        let fine = edge.fine * bright;
        let strongest = under.iter().fold(0.2_f32, |most, v| most.max(*v));
        let tint = under.map(|v| lerp(1.0, v / strongest, 0.3));
        e = colour::mix(e, tint, (light * 1.25).clamp(0.0, 1.0) * (1.0 - fine));
        e = e.map(|v| v - 0.10 * fine * (1.25 - 0.5 * edge.facing));
        e = colour::mix(e, [ir, ig, ib], edge.border);
        e.map(|v| v.clamp(0.0, 1.0))
    }
}

/// Depth of the rim.
pub(crate) fn shoulder(half: f32, radii: [f32; 4], liquid: f32, k: f32) -> f32 {
    let round = radii.iter().fold(half, |least, r| least.min(*r));
    let frosted = (half * 0.62).min(30.0 * k).min(round);
    let beyond = (liquid - 1.0).max(0.0);
    let drop = (half * 0.5).min(8.0 * k + 0.18 * half) * (1.45 + 0.25 * beyond);
    let drop = drop.min((1.35 * round).max(10.0 * k));
    lerp(frosted, drop, liquid.min(1.0))
        .max(5.0 * k)
        .min(0.85 * half)
}

fn strengthen(e: Encoded, grey: f32, by: f32, liquid: f32) -> Encoded {
    let from = e.map(|v| v - grey);
    let up = from.iter().fold(f32::MIN, |most, v| most.max(*v));
    let down = -from.iter().fold(f32::MAX, |least, v| least.min(*v));
    let room = (((1.0 - grey) / up.max(1e-3)).min(grey / down.max(1e-3)) - 1.0).max(0.0);
    let more = (by - 1.0).max(0.0);
    let gain = lerp(by, 1.0 + more * room / (more + room).max(1e-3), liquid);
    from.map(|v| (grey + v * gain).clamp(0.0, 1.0))
}

/// Tone that glass gains on a page that is its opposite, `OPPOSED` in the shader.
const OPPOSED: f32 = 0.5;

fn opposed(bright: f32, side: f32) -> f32 {
    let level = bright.sqrt();
    lerp(
        smoothstep(0.75, 0.95, level),
        1.0 - smoothstep(0.1, 0.27, level),
        side,
    )
}

/// How much green a darkened yellow gives up, `AMBER` in the shader.
const AMBER: f32 = 0.7;

fn amber(e: Encoded, before: Encoded, side: f32, liquid: f32) -> Encoded {
    let most = |e: Encoded| e.into_iter().fold(0.0, f32::max);
    let lost = (1.0 - most(e) / most(before).max(1e-3)).clamp(0.0, 1.0);
    let [r, g, b] = e;
    let yellow = (r.min(g) - b).max(0.0);
    [r, g - AMBER * yellow * lost * (1.0 - side) * liquid, b]
}

/// Share of the squeeze, `SQUEEZE` in the shader.
const SQUEEZE: f32 = 0.6;

fn squeeze(e: Encoded, side: f32, lift: f32, liquid: f32) -> Encoded {
    let l = lift.min(0.99);
    let q = SQUEEZE * liquid * l / (1.0 - l);
    let most = e.iter().fold(0.0_f32, |most, v| most.max((v - side).abs()));
    e.map(|v| side + (v - side) * (1.0 - l) * (1.0 + q) / (1.0 + q * most))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "pixels of a window, exact up to 16 million"
)]
fn centre(pixel: u32) -> f32 {
    pixel as f32 + 0.5
}
