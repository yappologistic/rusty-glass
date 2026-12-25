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

use rune::compose::CpuEffectSite;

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

fn body(shape: &Shape) -> Body {
    let [x, y, w, h] = shape.rect;
    Body {
        centre: [x, y],
        half: [w, h],
        radii: shape.radii,
        reach: shape.fx[0],
    }
}

/// Paints the group at `site`.
pub(crate) fn paint(site: &mut CpuEffectSite<'_>, draw: &Draw) {
    let Some(backdrop) = site.backdrop else {
        return;
    };
    let bodies: Vec<Body> = draw.shapes.iter().map(body).collect();
    let mut light = Light::default();
    let mut last = Last::default();
    let bleed = BLEED * site.scale;
    // A pixel this far from every box around a piece has no glass and no shadow, however deep the
    // joins are.
    let reach = bodies.iter().fold(0.0_f32, |most, b| most.max(b.reach));
    let bounds = Bounds {
        reach,
        far: bleed + 1.2 * reach,
    };
    let [left, top, width, height] = site.scissor;
    for y in top..top + height {
        for x in left..left + width {
            let p = [centre(x) + site.origin[0], centre(y) + site.origin[1]];
            let Some((field, shape)) = nearest(p, &bodies, &draw.shapes, bounds) else {
                continue;
            };
            if field.distance > bleed {
                continue;
            }
            let clip = site.clip_alpha(p);
            let Some([r, g, b, there]) = backdrop.get_premul_rgba(x, y).filter(|_| clip > 0.0)
            else {
                continue;
            };
            // Glass shows what is behind it, and where nothing is it is not to be seen.
            if there <= 0.0 {
                continue;
            }
            let paint = pixel(
                light.of([r, g, b].map(|v| v / there)),
                p,
                (field, shape),
                (&bodies, &draw.shapes),
                (draw.style, site.scale),
                &mut last,
            );
            site.target
                .blend_over_rgba(x, y, paint.map(|v| v * clip * there));
        }
    }
}

/// How far a pixel looks for pieces, in pixels.
#[derive(Clone, Copy)]
struct Bounds {
    /// The longest reach in the group.
    reach: f32,
    far: f32,
}

/// The last colour of the glass and what it was made from. Along a straight edge over an even page
/// a whole row is of one.
#[derive(Default)]
struct Last {
    from: Option<[u32; 7]>,
    colour: Encoded,
}

impl Last {
    fn of(
        &mut self,
        under: Encoded,
        field: Field,
        shape: &Shape,
        make: impl FnOnce() -> Encoded,
    ) -> Encoded {
        let [r, g, b] = under.map(f32::to_bits);
        let [nx, ny] = field.normal.map(f32::to_bits);
        // The place of a piece tells it from the others of its group.
        let place = shape.rect[0].to_bits() ^ shape.rect[1].to_bits().rotate_left(16);
        let from = [r, g, b, field.distance.to_bits(), nx, ny, place];
        if self.from != Some(from) {
            *self = Self {
                from: Some(from),
                colour: make(),
            };
        }
        self.colour
    }
}

/// The colour of the last pixel and its luminance. Neighbours are often of one colour, and the
/// luminance is what costs most of all here.
#[derive(Default)]
struct Light {
    colour: Encoded,
    luminance: f32,
}

impl Light {
    fn of(&mut self, colour: Encoded) -> (Encoded, f32) {
        if self.colour.map(f32::to_bits) != colour.map(f32::to_bits) {
            *self = Self {
                colour,
                luminance: colour::luminance(colour),
            };
        }
        (self.colour, self.luminance)
    }
}

/// No point of a piece is nearer than its box.
fn away_from_box(p: [f32; 2], body: &Body) -> f32 {
    let x = (p[0] - body.centre[0]).abs() - body.half[0];
    let y = (p[1] - body.centre[1]).abs() - body.half[1];
    x.max(y)
}

/// The outline at `p`, and the piece that is nearest to it. `None` where all are far.
fn nearest<'a>(
    p: [f32; 2],
    bodies: &[Body],
    shapes: &'a [Shape],
    bounds: Bounds,
) -> Option<(Field, &'a Shape)> {
    let mut found: Option<(Field, &Shape)> = None;
    // Those that can join there: what is farther than the nearest by the longest reach neither
    // joins it nor comes below it with another.
    let mut near = [Body::default(); MAX_PIECES];
    let mut count = 0;
    let mut limit = bounds.far;
    let mut second = f32::MAX;
    for (body, shape) in bodies.iter().zip(shapes) {
        if away_from_box(p, body) >= limit {
            continue;
        }
        let field = body.field(p);
        if let Some(slot) = near.get_mut(count) {
            *slot = *body;
            count += 1;
        }
        match found {
            Some((first, _)) if first.distance <= field.distance => {
                second = second.min(field.distance);
            }
            _ => {
                second = found.map_or(second, |(first, _)| first.distance);
                found = Some((field, shape));
                limit = limit.min(field.distance + bounds.reach.max(0.5));
            }
        }
    }
    let (first, shape) = found?;
    let joins = bounds.reach >= 0.5 && second - first.distance < bounds.reach;
    let field = if joins {
        shape::joined(p, near.get(..count)?)?
    } else {
        first
    };
    Some((field, shape))
}

/// Points by which a piece may be farther away than the nearest one and still have a say in the
/// shadow, `NEAR` in the shader.
const NEAR: f32 = 10.0;

/// Premultiplied colour to lay over `under`.
#[expect(clippy::many_single_char_names, reason = "the names of the formula")]
fn pixel(
    (under, bright): (Encoded, f32),
    p: [f32; 2],
    (field, shape): (Field, &Shape),
    (bodies, shapes): (&[Body], &[Shape]),
    (style, k): (Style, f32),
    last: &mut Last,
) -> [f32; 4] {
    let presence = shape.fx[1];
    let cover = (0.5 - field.distance).clamp(0.0, 1.0);
    let mut shade = 0.0;
    if cover < 1.0 {
        let (cast, high) = caster(p, bodies, shapes, k);
        let down = lerp(5.0, 8.0, high) * k;
        let below = bodies
            .iter()
            .map(|body| body.field([p[0], p[1] - down]).distance)
            .fold(f32::MAX, f32::min);
        let bleed = BLEED * k;
        shade = lerp(0.15, 0.20, high) / (1.0 + (below / (lerp(4.6, 7.0, high) * k)).exp())
            + 0.10 * (-field.distance.max(0.0) / (1.3 * k)).exp();
        shade *= cast * style.shadow * lerp(1.7, 1.0, bright.sqrt());
        shade *= 1.0 - smoothstep(bleed * 0.6, bleed, field.distance);
    }
    if cover <= 0.0 {
        return [0.0, 0.0, 0.0, shade];
    }
    let [r, g, b] = last.of(under, field, shape, || {
        glass(under, bright, field, shape, (style, k))
    });
    let alpha = cover * smoothstep(0.0, 0.3, presence);
    [
        r * alpha,
        g * alpha,
        b * alpha,
        alpha + (1.0 - alpha) * shade,
    ]
}

/// How strong a shadow falls at `p`, and how high the piece lies that casts it: of the pieces that
/// are about as near.
fn caster(p: [f32; 2], bodies: &[Body], shapes: &[Shape], k: f32) -> (f32, f32) {
    let away = |body: &Body| body.field(p).distance;
    let least = bodies.iter().map(away).fold(f32::MAX, f32::min);
    let mut found = (0.0_f32, 0.0_f32);
    for (body, shape) in bodies.iter().zip(shapes) {
        let near = (1.0 - (away(body) - least) / (NEAR * k)).clamp(0.0, 1.0);
        let half = shape.rect[2].min(shape.rect[3]);
        found.0 = found.0.max(near * shape.fx[1]);
        found.1 = found.1.max(near * smoothstep(40.0, 68.0, half / k));
    }
    found
}

/// Colour of the material over `under`.
fn glass(
    under: Encoded,
    bright: f32,
    field: Field,
    shape: &Shape,
    (style, k): (Style, f32),
) -> Encoded {
    let [tr, tg, tb, density] = shape.tone;
    let [ir, ig, ib, lift] = shape.ink;
    let [_, presence, _, clear] = shape.fx;
    let [side, rim, _, pool] = shape.more;
    let chroma = shape.touch[3];
    let (tone, liquid) = ([tr, tg, tb], style.liquid.min(1.0));
    let inside = (-field.distance).max(0.0);
    let half = shape.rect[2].min(shape.rect[3]);
    let depth = shoulder(half, shape.radii, style.liquid, k);
    let pale = grey(tone);
    let drowned = bright * (1.0 - pale);
    let against = drowned.max((1.0 - bright) * pale);

    let level = grey(under);
    let mut e = strengthen(under, level, lerp(1.0, chroma, presence), liquid);
    let dim = 1.0 - 0.36 * clear * smoothstep(0.3, 1.0, level);
    let beyond = (style.liquid - 1.0).max(0.0);
    let brim = (1.0 - inside / (depth * (1.0 - 0.3 * liquid - 0.1 * beyond))).clamp(0.0, 1.0);
    let open = 1.0
        - lerp(0.34, 0.5, liquid)
            * brim
            * brim
            * style.lens
            * (1.0 - clear)
            * (1.0 - lerp(0.6, 0.92, liquid) * against);
    let apart = opposed(bright, side) * (1.0 - clear);
    let pool = pool * lerp(smoothstep(0.0, 0.6, inside / half), 1.0, apart);
    let dense = 1.0 - (1.0 - (density + pool).min(1.0)) * (1.0 - OPPOSED * apart);
    let before = e.map(|v| v * dim);
    e = squeeze(before, side, lift * open * presence, liquid);
    e = amber(e, before, side, liquid);
    e = colour::mix(e, tone, dense * open * presence);

    let [nx, ny] = field.normal;
    let facing = (nx * LIGHT[0] + ny * LIGHT[1]) / nx.hypot(ny).max(1e-4);
    let least = lerp(0.16, lerp(0.06, 0.24, pale), liquid);
    let lobe = least + (1.0 - least) * facing * facing * if facing > 0.0 { 1.0 } else { 0.72 };
    let wide = lerp(4.0, lerp(1.8, 3.0, pale), liquid);
    let fall = |width: f32| (-inside / (width * k)).exp();
    let line = fall(lerp(0.9, 1.0, liquid)) * lerp(0.66, 1.25, liquid)
        + fall(wide) * lerp(0.15, 0.30, liquid);
    let caught = lerp(lerp(0.55, 0.95, liquid), 1.3, level);
    let gleam = style.rim * presence;
    let light = line * lobe * caught * gleam * rim * (1.0 - lerp(0.75, 0.45, liquid) * drowned);
    let shoulder = (fall(6.0) - fall(1.2)) * (0.35 + 0.65 * lobe) * caught;
    let round = shape.radii.iter().fold(half, |least, r| least.min(*r));
    let dome = (1.0 - inside / (0.5 * half).min(round.max(1.0))).clamp(0.0, 1.0);
    let lit_side = facing * dome * liquid * gleam;
    let shade = lerp(0.03, 0.13, pale) * shoulder * gleam * (1.0 - 0.6 * liquid)
        + lit_side.max(0.0) * dome * lerp(0.10, 0.12, pale);
    let gather = (-lit_side).max(0.0).powf(lerp(3.0, 1.5, pale))
        * lerp(0.13, 0.45, pale)
        * (1.0 - 0.6 * drowned);
    e = e.map(|v| (v - shade).max(0.0));
    e = colour::mix(e, [1.0; 3], gather);
    let edge = (inside - 0.4 * k) / (0.7 * k);
    let fine = (-edge * edge).exp() * bright * pale * lerp(0.6, 1.0, liquid) * gleam;
    let strongest = under.iter().fold(0.2_f32, |most, v| most.max(*v));
    let tint = under.map(|v| lerp(1.0, v / strongest, 0.3));
    e = colour::mix(e, tint, (light * 1.25).clamp(0.0, 1.0) * (1.0 - fine));
    e = e.map(|v| v - 0.10 * fine * (1.25 - 0.5 * facing));
    if style.border > 0.0 {
        let share = (style.border * k - inside + 0.5).clamp(0.0, 1.0);
        e = colour::mix(e, [ir, ig, ib], share);
    }
    e.map(|v| v.clamp(0.0, 1.0))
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
