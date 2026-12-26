//! The GPU side: blurring what is behind a group, and drawing the group over it.
//!
//! # Optics
//!
//! What separates this from a tinted rectangle is the edge. The middle of the glass is flat, and the
//! picture behind it stays where it is. Toward the rim the glass is a thick drop, whose measures are
//! those of Apple's own glass (<https://developer.apple.com/videos/play/wwdc2025/219/>, from 15:16 on):
//!
//! - The bent rim of a bar is a quarter of its height deep. A panel four times as high has a rim 1.7
//!   times that. It is never deeper than 1.35 times the radius of the corners, or a crease would show
//!   along their diagonals.
//! - Across it the shift grows as the slope of a quarter of a circle does, to 2.4 times the depth at
//!   the edge. So the outermost part stands the other way round. A test holds the curve against six
//!   points of Apple's film, and others that the middle is left alone and that in any frame in which
//!   pieces join the picture is not torn.
//! - The picture is as soft in the rim as in the middle. A sharp rim around a soft middle was a comb
//!   of streaks that ended in a seam.
//! - Where one pixel covers a long stretch of the picture, it shows the mean of nine samples along
//!   it.
//! - Red bends least, on clear glass only and faintly. Apple's regular glass has no fringe, so there
//!   the nine samples weigh the same in every colour.
//! - The sharp share under a symbol is read from the window itself, in all its pixels. The rim, and
//!   glass that carries words, read the first step of the blur, which has half of them: small text
//!   behind small text is easier to tell apart when it is softer.
//! - The edge of a small piece takes its picture from up to 24 points outside of the piece. That is
//!   less than the window is copied around its group, but near the edge of the window, or of what cuts
//!   the group off, there is no more of it. There the lens sees the copy in a mirror.
//!
//! The edge light comes from above and a little from the left. The top is the brightest, the bottom has
//! four fifths of that, and little is left at the sides. How strong it is follows what lies just
//! outside, so the line changes along the edge as the picture does. Where there is no light, at the
//! sides, a dark line not a point wide lies just outside of the edge: Apple added a "darkened edge" in
//! 2026 (<https://developer.apple.com/videos/play/wwdc2026/102/>, 22:40). A thick drop is a lens for
//! light as well: the side where it enters lies in shade, and it is gathered on the inside of the
//! other. That is what still says glass over an empty page. All of this light goes through the glass
//! and takes some of its colour along. On a page about as bright as itself it would only blur the edge,
//! so dark glass has none there, nor the dark line.
//!
//! The shadow is that of a group and not of a pixel: faint over a plain page, and nearly four times as
//! deep over words, where glass needs more to stand off. Apple's glass does this too
//! (<https://developer.apple.com/videos/play/wwdc2025/219/>, 11:32). One small pass more finds out
//! how much detail there is: two reads for every pixel around the pieces, or for four of them on a
//! dense screen. Fewer places, spread at random, made the shadow flicker under a text that scrolls.
//! The vertex shader takes the mean of that, so it is the same for all pieces. What it reads has at
//! most [`TEXELS`] texels on a side, because it runs four times for each piece.
//!
//! # Frosted
//!
//! Below the strength the material was designed at it goes over into frosted glass: a dual filter
//! blur (M. Bjørge, *Bandwidth-Efficient Rendering*, SIGGRAPH 2015) of 4 points at 32 points of
//! height to 10 points from 136, so larger pieces read as thicker. Its rim is wide and bends
//! little: the shift grows by 0.7 of a pixel per pixel, so nothing is seen twice, and the rim is
//! three quarters frost, because a stretched picture would be a comb of streaks.
//!
//! # Colour
//!
//! Light is blurred and bent as light: a window that blends in sRGB hands its picture over in
//! encoded values, and the first step of the blur decodes them. The tone is mixed in encoded
//! values, for the reason in the module `colour`.
//!
//! # Passes
//!
//! For each group: `n` steps down and `n - 1` up in half floats, over the group's own region of
//! the window, then one instanced draw into the window. The blur keeps its width in points at
//! any scale because `n` follows the scale and the deepest step mixes two levels. Of the steps up a
//! wide blur leaves out the last one or two, which cost the most, and where no pixel would show the
//! blurred picture all are left out.
//!
//! The first step down reads and writes three quarters of all that the blur does, so what counts
//! is the size of the region, not `n`. A pass clears and stores its whole target, also what lies
//! outside its scissor. On a card that draws in tiles the clear is free and the store goes to
//! memory, tile by tile
//! (<https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/picking-the-most-efficient-load-store-operations>).
//! So a group gets textures of about its own size, not those of the largest group.
//!
//! Smaller formats were weighed. Eight bits a channel round once more in every step, and the
//! material strengthens colour up to 2.8 times after that: flat pages would show bands. Packed
//! floats without alpha cannot tell where nothing lies behind the glass.

use std::sync::{MutexGuard, PoisonError};

use rune::compose::DeviceKey;
use rune::render::{EffectPhase, EffectSite};
use rune::wgpu;

use crate::adapt::{Ask, Meter};
use crate::motion::interpolate;

/// Most pieces in one group. The uniform block has room for as many.
pub const MAX_PIECES: usize = 16;
/// Points around the pieces that shadows need, and as far as the lens looks out of them.
pub(crate) const BLEED: f32 = 28.0;

const LEVELS: usize = 6;
/// Width of the blur after this many steps down and back, in pixels: the standard deviation of a
/// Gaussian with the same second moment, measured by blurring a point.
const WIDTHS: [f32; LEVELS] = [1.7, 3.8, 7.7, 15.5, 31.1, 62.2];
/// The steps up end at the level that is this many above the deepest, or at the first one. The texels
/// there are a quarter of the blur's width at most, and pictures made of them are at most one level
/// away from those of all steps. With 3 it is two.
const FINE: usize = 4;
const HALF_FLOAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// How much detail there is, and for how much of the texel that holds.
const DETAIL: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
/// Pairs of places along the side of a cell, and points between the two of a pair: about a stem of a
/// letter and the gap beside it.
const PAIRS: f32 = 8.0;
pub(crate) const APART: f32 = 2.0;
/// Most texels of that along a side. In a larger group each stands for several cells of pairs.
const TEXELS: u32 = 32;
/// The largest alignment wgpu asks of a dynamic uniform offset.
const ALIGN: u64 = 256;
const ALIGN_BYTES: usize = 256;
/// Eight floats.
const STEP_BYTES: u64 = 32;
const HEAD_FLOATS: usize = 36;
const SHAPE_FLOATS: usize = 32;
const GROUP_BYTES: u64 = ((HEAD_FLOATS + SHAPE_FLOATS * MAX_PIECES) * 4) as u64;
/// Where the steps of a group begin, after its shapes.
const STEPS: u64 = GROUP_BYTES.next_multiple_of(ALIGN);
/// Room for one group: its shapes, then its steps down and up.
const STRIDE: u64 = STEPS + ALIGN * (2 * LEVELS as u64 - 1);
/// Frames for which textures are kept that no group uses, or only a much smaller one. A menu that
/// opens again soon finds them.
const IDLE_FRAMES: u32 = 240;
/// Most sets of textures at a time.
const SETS: usize = 4;
/// Sides of a texture are a multiple of this, so that a group that grows a little fits.
const ROOM: u32 = 32;
/// Formats that are drawn to at a time: the window's, and that of the layers a group may lie in.
const FORMATS: usize = 3;

/// One piece, in device pixels of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Shape {
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub tone: [f32; 4],
    pub ink: [f32; 4],
    pub fx: [f32; 4],
    pub touch: [f32; 4],
    pub more: [f32; 4],
    pub page: [f32; 4],
}

/// How a whole group is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Style {
    pub lens: f32,
    /// 0 for frosted glass, 1 for liquid glass as it was designed, 2 at full strength.
    pub liquid: f32,
    pub rim: f32,
    pub shadow: f32,
    /// Points.
    pub border: f32,
    /// Standard deviation of the blur in points. Liquid glass takes the light for its rim from it.
    pub frost: f32,
    /// The same for the light around the glass, which does not depend on its strength.
    pub around: f32,
}

/// Blur for a piece of this height, both in points.
pub(crate) fn frost(height: f32) -> f32 {
    interpolate(height, &[(32.0, 4.0), (136.0, 10.0)])
}

/// A group ready to draw. `slot` is its place in the frame's instances.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Draw {
    pub slot: u32,
    pub shapes: Vec<Shape>,
    pub style: Style,
    /// Pieces that turn with the page, and want to know how bright it is behind them.
    pub asks: Vec<Ask>,
}

/// Everything that does not depend on the size of anything. Only the last step draws into a target of
/// the window, so only its pipeline is made for a format.
struct Pipelines {
    glass: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    glass_module: wgpu::ShaderModule,
    down: wgpu::RenderPipeline,
    detail: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    glass_layout: wgpu::BindGroupLayout,
    detail_layout: wgpu::BindGroupLayout,
    step_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// What [`warm`] made, and the device it is for. It waits here for the first window, which takes it.
#[expect(
    clippy::disallowed_types,
    reason = "taken once by a window, and held only to move what lies in it"
)]
static READY: std::sync::Mutex<Option<(u64, Pipelines)>> = std::sync::Mutex::new(None);

/// Makes the pipelines before there is a window, for the format windows have. The last one costs
/// nearly all of the first frame, on some drivers even when they built the same one before.
pub(crate) fn warm(device: &wgpu::Device) {
    let mut pipelines = Pipelines::new(device);
    pipelines.need(device, wgpu::TextureFormat::Bgra8Unorm);
    *ready() = Some((device.key().as_u64(), pipelines));
}

/// Drops what no window took. It keeps its device alive.
pub(crate) fn cool() {
    ready().take();
}

fn ready() -> MutexGuard<'static, Option<(u64, Pipelines)>> {
    // It is only ever taken out or put in whole.
    READY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One of the textures of a set: a chain and a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Down(usize),
    Up(usize),
}

/// What a step reads, besides the uniforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reads {
    source: Level,
    base: Level,
}

/// Two chains of textures, and the bind groups made for them.
struct Textures {
    size: [u32; 2],
    down: Vec<wgpu::TextureView>,
    /// Made when a step first ends in one: the first is three eighths of all, and a wide blur has no
    /// use for it.
    up: Vec<Option<wgpu::TextureView>>,
    /// How much detail the window has.
    detail: wgpu::TextureView,
    /// One for each way they have been read. There are 14.
    groups: Vec<(Reads, wgpu::BindGroup)>,
    /// Frames since a group used them. 0 in the frame that does.
    idle: u32,
    /// How often they were used for a group that is much smaller.
    loose: u32,
}

/// GPU resources, made on first use and kept while the device lives. What they hold is bounded:
/// at most [`SETS`] sets of textures, each no larger than half the window, rounded up, and uniforms
/// of [`STRIDE`] bytes for each group of the fullest of the last frames, up to a power of two.
/// Groups of about the same size share their textures: each group is blurred and drawn before the
/// next one is blurred.
#[derive(Default)]
pub(crate) struct Painter {
    device: Option<DeviceKey>,
    pipelines: Option<Pipelines>,
    textures: Vec<Textures>,
    uniforms: Option<Uniforms>,
    /// Frames for which there was room for twice the groups or more.
    spare: u32,
    /// For glass that turns light and dark.
    pub meter: Meter,
    bound: Option<Bound>,
    /// Kept for its memory: the uniforms of one group.
    block: Vec<u8>,
}

/// The uniforms of all groups, each at its own place in one buffer.
struct Uniforms {
    buffer: wgpu::Buffer,
    /// What lies there now, for each group there is room for. Glass that stands still over a page
    /// that moves has nothing new to say.
    held: Vec<Vec<u8>>,
}

impl Uniforms {
    fn new(device: &wgpu::Device, room: usize) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass uniforms"),
            size: STRIDE * room as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            held: vec![Vec::new(); room],
        }
    }

    /// Sends the `block` of a group if it is not there already. Returns whether it was sent, and
    /// leaves some memory for the next one in `block`.
    fn put(&mut self, queue: &wgpu::Queue, index: usize, block: &mut Vec<u8>) -> bool {
        let Some(held) = self.held.get_mut(index).filter(|held| *held != block) else {
            return false;
        };
        queue.write_buffer(&self.buffer, STRIDE * index as u64, block);
        std::mem::swap(held, block);
        true
    }
}

/// What the second half of painting a slot takes from the first.
struct Bound {
    slot: u32,
    group: wgpu::BindGroup,
    offset: u32,
}

/// How a blur of a given width is made.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    /// Steps down.
    down: usize,
    /// The level at which the steps up end.
    end: usize,
    /// The share of the deepest step against the one before.
    share: f32,
}

fn plan(width: f32) -> Plan {
    let found = WIDTHS.iter().position(|reached| width <= *reached);
    let down = found.map_or(LEVELS, |index| index + 1);
    let end = down.saturating_sub(FINE);
    // Variances add, so the mix is in squares.
    let after = |steps: usize| steps.checked_sub(1).and_then(|index| WIDTHS.get(index));
    let [before, reached] = [down - 1, down].map(|steps| after(steps).map_or(0.0, |w| w * w));
    let share = (width * width - before) / (reached - before);
    Plan {
        down,
        end,
        share: share.clamp(0.0, 1.0),
    }
}

/// Pixels of a source that may be read: corner, size.
type Area = [f32; 4];

impl Painter {
    /// Call first in a frame: lets go of what another device made.
    pub(crate) fn meet(&mut self, key: DeviceKey) {
        if self.device != Some(key) {
            self.release();
            self.device = Some(key);
        }
    }

    /// Call at the start of a frame with the number of groups in it.
    pub(crate) fn begin(&mut self, device: &wgpu::Device, groups: usize) {
        self.bound = None;
        age(&mut self.textures);
        let has = self.uniforms.as_ref().map_or(0, |all| all.held.len());
        let room = if groups == 0 {
            0
        } else {
            groups.next_power_of_two()
        };
        self.spare = if room < has { self.spare + 1 } else { 0 };
        if room > has || self.spare > IDLE_FRAMES {
            self.spare = 0;
            self.uniforms = None;
            // They hold the old buffer.
            for textures in &mut self.textures {
                textures.groups.clear();
            }
        }
        if room > 0 && self.uniforms.is_none() {
            self.uniforms = Some(Uniforms::new(device, room));
        }
    }

    pub(crate) fn texture_bytes(&self) -> u64 {
        self.textures.iter().map(Textures::bytes).sum()
    }

    pub(crate) fn release(&mut self) {
        *self = Self::default();
    }

    /// Drops what the next frame can make again quickly: all of it, or only what the last frame did
    /// not use. A window at rest has no next frame in which it would go by itself. Returns whether
    /// there was any.
    pub(crate) fn trim(&mut self, all: bool) -> bool {
        self.bound = None;
        if all {
            self.meter.reset();
        }
        let before = self.textures.len();
        self.textures.retain(|textures| !all && textures.idle == 0);
        let dropped = self.textures.len() < before;
        if self.textures.is_empty() {
            self.uniforms = None;
        }
        dropped
    }

    /// Draws the group at `site`. `index` is its place among the groups of this frame.
    pub(crate) fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        phase: EffectPhase<'_, '_>,
        site: &EffectSite<'_>,
        (index, draw): (usize, &Draw),
    ) {
        match phase {
            EffectPhase::Backdrop(encoder) => {
                self.bound = self.blur(device, queue, encoder, site, (index, draw));
            }
            EffectPhase::Draw(pass) => {
                if let (Some(pipelines), Some(bound)) = (&self.pipelines, &self.bound)
                    && bound.slot == site.index
                    && let Some(pipeline) = pipelines.glass(site.format)
                {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, &bound.group, &[bound.offset]);
                    let count = draw.shapes.len().min(MAX_PIECES);
                    pass.draw(0..4, 0..u32::try_from(count).unwrap_or(0));
                }
            }
        }
    }

    fn blur(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        site: &EffectSite<'_>,
        (index, draw): (usize, &Draw),
    ) -> Option<Bound> {
        let backdrop = site.backdrop?;
        let far = plan(draw.style.around * site.scale).down;
        // Where no frost is seen one step will do.
        let seen = if shows_frost(draw) {
            draw.style.frost
        } else {
            0.0
        };
        let Plan { down, end, share } = plan(seen * site.scale);
        let deepest = down.max(far);
        let (region, copied) = region(site, draw, float(1_u32 << deepest))?;
        let pipelines = self.pipelines.get_or_insert_with(|| Pipelines::of(device));
        pipelines.need(device, site.format);
        let half = |length: u32| (length / 2).next_multiple_of(ROOM);
        let size = [region[2], region[3]].map(|v| half(pixels(v)));
        let [_, _, w, h] = site.scissor;
        let most = [w, h].map(|v| half(v.saturating_add(2 << deepest)));
        let textures = fitting(&mut self.textures, device, size, most)?;
        let all = self.uniforms.as_mut()?;
        let uniforms = &all.buffer;
        let start = STRIDE * index as u64;
        self.block.clear();
        // The sizes of the textures that are shown, as shares of the region.
        let shares = [far, end + 1].map(|steps| 1.0 / float(1_u32 << steps));
        // Without a shadow there is nothing to measure for.
        let shadow = draw.style.shadow > 0.0;
        let places = shadow.then(|| Places::of(site.scale, region));
        pack(
            &mut self.block,
            site,
            draw,
            (region, copied),
            (shares, places.as_ref()),
        );
        if let Some(places) = &places {
            let group = pipelines.looks(device, uniforms, backdrop);
            let start = u32::try_from(start).ok()?;
            let target = (&textures.detail, places.texels);
            cover(encoder, &pipelines.detail, (&group, start), target);
        }

        let mut steps = Steps {
            encoder,
            block: &mut self.block,
            start,
            encoded: site.srgb_blend,
        };
        let part = |level: usize| {
            let shrink = float(1_u32 << (level + 1));
            [0.0, 0.0, region[2] / shrink, region[3] / shrink]
        };
        // The window's picture is another one every time the window is resized, so what reads it is
        // not kept.
        let first = pipelines.reads(device, uniforms, [backdrop, backdrop]);
        let offset = [region[0], region[1]];
        let target = textures.down.first()?;
        steps.run(
            &pipelines.down,
            &first,
            (copied, offset),
            (target, part(0)),
            1.0,
        );
        steps.encoded = false;
        for level in 1..deepest {
            let source = Level::Down(level - 1);
            let reads = Reads {
                source,
                base: source,
            };
            let group = textures.group(device, pipelines, uniforms, reads)?;
            let from = (part(level - 1), [0.0; 2]);
            let target = (textures.down.get(level)?, part(level));
            steps.run(&pipelines.down, &group, from, target, 1.0);
        }
        let mut frost = Level::Down(down - 1);
        for level in (end..down - 1).rev() {
            let base = Level::Down(level);
            let reads = Reads {
                source: frost,
                base,
            };
            let group = textures.group(device, pipelines, uniforms, reads)?;
            let from = (part(level + 1), [0.0; 2]);
            let target = (textures.target(device, level)?, part(level));
            // Only the deepest step up mixes two levels.
            let share = if level + 2 == down { share } else { 1.0 };
            steps.run(&pipelines.up, &group, from, target, share);
            frost = Level::Up(level);
        }
        let texel = float(1_u32 << far);
        let place = |ask: &Ask| {
            let [x, y, w, h] = ask.rect;
            let [x, y] = [x - region[0], y - region[1]];
            Ask {
                rect: [x, y, w, h].map(|v| v / texel),
                ..*ask
            }
        };
        self.meter.copy(
            device,
            encoder,
            textures.down.get(far - 1)?.texture(),
            [region[2], region[3]].map(|side| pixels(side / texel)),
            draw.asks.iter().map(place).collect(),
        );
        let ambient = Level::Down(far - 1);
        let views = [
            textures.down.first()?,
            textures.view(frost)?,
            textures.view(ambient)?,
            backdrop,
            &textures.detail,
        ];
        let bound = Bound {
            slot: site.index,
            group: pipelines.shows(device, uniforms, views),
            offset: u32::try_from(start).ok()?,
        };
        all.put(queue, index, &mut self.block);
        Some(bound)
    }
}

/// Whether the blurred picture can be seen in any pixel of the group. It lies under the tone and
/// lights the rim. The glass of someone who asked for more contrast has neither.
fn shows_frost(draw: &Draw) -> bool {
    let solid = |shape: &Shape| shape.tone[3] >= 1.0 && shape.fx[1] >= 1.0;
    draw.style.rim > 0.0 || draw.style.lens > 0.0 || !draw.shapes.iter().all(solid)
}

/// Starts a frame: lets go of what no group used for long.
fn age(sets: &mut Vec<Textures>) {
    sets.retain_mut(|set| {
        set.idle += 1;
        set.idle <= IDLE_FRAMES
    });
}

/// Textures of at least `size`. Where those of the last frame got too small, new ones have room to
/// grow toward `most`, which is all the group may ever cover: a menu that opens would need larger
/// ones every few frames.
///
/// Textures of more than twice the area are taken as well, or a menu that closes would need new ones
/// too, but not for long: a small group beside a large one gets its own.
fn fitting<'a>(
    sets: &'a mut Vec<Textures>,
    device: &wgpu::Device,
    size: [u32; 2],
    most: [u32; 2],
) -> Option<&'a mut Textures> {
    let area = |[w, h]: [u32; 2]| u64::from(w) * u64::from(h);
    let full = sets.len() >= SETS;
    let best = sets
        .iter_mut()
        .enumerate()
        .filter(|(_, set)| set.size[0] >= size[0] && set.size[1] >= size[1])
        .min_by_key(|(_, set)| area(set.size));
    let found = if let Some((index, set)) = best {
        if area(set.size) > 2 * area(size) {
            set.loose += 1;
        }
        if set.loose <= IDLE_FRAMES || full {
            index
        } else {
            set.loose = 0;
            if set.idle > 0 {
                // Unless another group of this frame still wants them, they go with it.
                set.idle = IDLE_FRAMES;
            }
            sets.push(Textures::new(device, size));
            sets.len() - 1
        }
    } else {
        // What the last frame did not need is of a size that has passed. While a window is resized
        // the sets of every size on the way must not add up.
        sets.retain(|set| set.idle <= 1);
        let mut size = size;
        if sets.iter().any(|set| set.idle == 1) {
            let [w, h] = size;
            size = [w.max(most[0].min(w + w / 2)), h.max(most[1].min(h + h / 2))]
                .map(|side| side.next_multiple_of(ROOM));
        }
        if sets.len() >= SETS {
            // One that is large enough for whatever the oldest one was for takes its place.
            let (index, old) = sets.iter().enumerate().max_by_key(|(_, set)| set.idle)?;
            size = [old.size[0].max(size[0]), old.size[1].max(size[1])];
            sets.remove(index);
        }
        sets.push(Textures::new(device, size));
        sets.len() - 1
    };
    let set = sets.get_mut(found)?;
    set.idle = 0;
    Some(set)
}

/// The part of the window a group reads, and the part of it that was copied into the backdrop. That
/// is as large as the window and has every pixel where the window has it, also in a layer, which
/// begins at `site.origin`.
///
/// It starts and ends on a multiple of `grid`, the size of the coarsest texels of the blur, so that
/// they stay where they are while a group moves and the frost does not crawl.
fn region(site: &EffectSite<'_>, draw: &Draw, grid: f32) -> Option<(Area, Area)> {
    let bleed = BLEED * site.scale;
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for shape in &draw.shapes {
        let [x, y, w, h] = shape.rect;
        lo = [lo[0].min(x - w - bleed), lo[1].min(y - h - bleed)];
        hi = [hi[0].max(x + w + bleed), hi[1].max(y + h + bleed)];
    }
    // The copy covers the slot's clipped rectangle with its bleed, and nothing past the target.
    let [x, y, w, h] = site.scissor.map(float);
    let [x, y] = [x + site.origin[0], y + site.origin[1]];
    let copied = [x, y, w, h];
    lo = [lo[0].max(x), lo[1].max(y)];
    hi = [hi[0].min(x + w), hi[1].min(y + h)];
    if hi[0] <= lo[0] || hi[1] <= lo[1] {
        return None;
    }
    // Beyond the copy its last row and column go on. The first texel there shows them alone, so one
    // is taken along.
    let lo = lo.map(|v| ((v - 2.0) / grid).floor() * grid);
    let hi = hi.map(|v| ((v + 2.0) / grid).ceil() * grid);
    Some(([lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1]], copied))
}

/// Pixels from one place where detail is looked for to the next. Where a point has more than one pixel
/// the mean of four stands for them, which is one read for the card.
pub(crate) fn every(scale: f32) -> f32 {
    if scale < 1.6 { 1.0 } else { 2.0 }
}

/// Where a group looks at the page for detail.
struct Places {
    /// Pixels from one place to the next.
    every: f32,
    /// Pixels from one end of a pair to the other, down and across.
    apart: f32,
    /// Cells along the side of a texel.
    cells: f32,
    /// Texels in use.
    texels: [u32; 2],
}

impl Places {
    fn of(scale: f32, [_, _, width, height]: Area) -> Self {
        let every = every(scale);
        let in_sides = |length: f32| [width, height].map(|v| (v / length).ceil().max(1.0));
        let cell = PAIRS * every;
        let [wide, high] = in_sides(cell * float(TEXELS));
        let cells = wide.max(high);
        Self {
            every,
            apart: (APART * scale).round(),
            cells,
            texels: in_sides(cell * cells).map(|side| pixels(side).min(TEXELS)),
        }
    }
}

/// Writes the uniforms of a group, up to where its steps begin.
fn pack(
    out: &mut Vec<u8>,
    site: &EffectSite<'_>,
    draw: &Draw,
    (region, copied): (Area, Area),
    ([ambient, frost], places): ([f32; 2], Option<&Places>),
) {
    let style = draw.style;
    let count = draw.shapes.len().min(MAX_PIECES);
    write(out, &site.origin);
    write(out, &site.size.map(float));
    write(out, &region);
    let numbers = [
        site.scale,
        u16::try_from(count).map_or(0.0, f32::from),
        if site.srgb_blend { 1.0 } else { 0.0 },
        style.lens,
        style.rim,
        style.shadow,
        style.border * site.scale,
        BLEED * site.scale,
        ambient,
        style.liquid,
    ];
    write(out, &numbers);
    write(out, &site.fade_stops);
    write(out, &site.instance.clip);
    write(out, &site.instance.fade.map(f32::from_bits));
    let [x, y, w, h] = copied;
    write(out, &[x, y, x + w, y + h]);
    let places = places.map_or([0.0; 3], |p| [p.every, p.apart, p.cells]);
    write(out, &[frost]);
    write(out, &places);
    for shape in draw.shapes.iter().take(MAX_PIECES) {
        for part in [
            shape.rect,
            shape.radii,
            shape.tone,
            shape.ink,
            shape.fx,
            shape.touch,
            shape.more,
            shape.page,
        ] {
            write(out, &part);
        }
    }
    out.resize(usize::try_from(STEPS).unwrap_or(0), 0);
}

/// Whole pixels in a length that is not negative.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a length in a window: positive, and far below the limit"
)]
pub(crate) fn pixels(length: f32) -> u32 {
    length as u32
}

#[expect(
    clippy::cast_precision_loss,
    reason = "pixels of a window, exact up to 16 million"
)]
pub(crate) fn float(pixels: u32) -> f32 {
    pixels as f32
}

fn write(out: &mut Vec<u8>, values: &[f32]) {
    out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
}

/// Records the blur, one render pass per step.
struct Steps<'a> {
    encoder: &'a mut wgpu::CommandEncoder,
    /// The uniforms of the group, which each step adds its own to.
    block: &'a mut Vec<u8>,
    /// Where they will lie in the buffer.
    start: u64,
    /// Whether the source of the next step holds encoded values, as the picture of a window that
    /// blends in sRGB does. Light is blurred, not its encoding, so the first step decodes them.
    encoded: bool,
}

impl Steps<'_> {
    fn run(
        &mut self,
        pipeline: &wgpu::RenderPipeline,
        group: &wgpu::BindGroup,
        (area, offset): (Area, [f32; 2]),
        (target, part): (&wgpu::TextureView, Area),
        share: f32,
    ) {
        let [x, y, w, h] = area;
        let at = self.start + self.block.len() as u64;
        write(
            self.block,
            &[
                offset[0],
                offset[1],
                share,
                if self.encoded { 1.0 } else { 0.0 },
                x + 0.5,
                y + 0.5,
                x + w - 0.5,
                y + h - 0.5,
            ],
        );
        self.block
            .resize(self.block.len().next_multiple_of(ALIGN_BYTES), 0);
        let size = [part[2], part[3]].map(|side| pixels(side).max(1));
        let group = (group, u32::try_from(at).unwrap_or(0));
        cover(self.encoder, pipeline, group, (target, size));
    }
}

/// A pass that draws `size` pixels of a texture, from its corner on, and leaves nothing beside them.
fn cover(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    (group, offset): (&wgpu::BindGroup, u32),
    (view, size): (&wgpu::TextureView, [u32; 2]),
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("glass blur"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_scissor_rect(0, 0, size[0], size[1]);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[offset]);
    pass.draw(0..3, 0..1);
}

fn uniform(buffer: &wgpu::Buffer, size: u64) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding: 0,
        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset: 0,
            size: wgpu::BufferSize::new(size),
        }),
    }
}

fn view(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

fn sampler(binding: u32, sampler: &wgpu::Sampler) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::Sampler(sampler),
    }
}

/// A texture of a chain whose first level has this `size`.
fn blank(
    device: &wgpu::Device,
    size: [u32; 2],
    index: usize,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glass blur"),
        size: wgpu::Extent3d {
            width: (size[0] >> index).max(1),
            height: (size[1] >> index).max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Textures {
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        Self {
            size,
            down: (0..LEVELS)
                .map(|index| blank(device, size, index, HALF_FLOAT))
                .collect(),
            up: vec![None; LEVELS - 1],
            detail: blank(device, [TEXELS; 2], 0, DETAIL),
            groups: Vec::new(),
            idle: 0,
            loose: 0,
        }
    }

    /// Eight bytes a texel, in every level that was made, and four for detail.
    fn bytes(&self) -> u64 {
        let level = |index: usize| -> u64 {
            let sides = self.size.map(|v| u64::from((v >> index).max(1)));
            sides.iter().product::<u64>() * 8
        };
        let up = self
            .up
            .iter()
            .enumerate()
            .filter(|(_, made)| made.is_some());
        (0..self.down.len()).map(level).sum::<u64>()
            + u64::from(TEXELS * TEXELS) * 4
            + up.map(|(index, _)| level(index)).sum::<u64>()
    }

    /// The texture that a step up ends in.
    fn target(&mut self, device: &wgpu::Device, index: usize) -> Option<&wgpu::TextureView> {
        let size = self.size;
        let made = self.up.get_mut(index)?;
        Some(made.get_or_insert_with(|| blank(device, size, index, HALF_FLOAT)))
    }

    fn view(&self, level: Level) -> Option<&wgpu::TextureView> {
        match level {
            Level::Down(index) => self.down.get(index),
            Level::Up(index) => self.up.get(index)?.as_ref(),
        }
    }

    /// The bind group for `reads`, made when it is first asked for.
    fn group(
        &mut self,
        device: &wgpu::Device,
        pipelines: &Pipelines,
        uniforms: &wgpu::Buffer,
        reads: Reads,
    ) -> Option<wgpu::BindGroup> {
        if let Some((_, group)) = self.groups.iter().find(|(made, _)| *made == reads) {
            return Some(group.clone());
        }
        let views = [self.view(reads.source)?, self.view(reads.base)?];
        let group = pipelines.reads(device, uniforms, views);
        self.groups.push((reads, group.clone()));
        Some(group)
    }
}

impl Pipelines {
    /// Those that [`warm`] made, if they are for this device, and new ones if not. Whatever was
    /// made for a device that no window took is dropped.
    fn of(device: &wgpu::Device) -> Self {
        match ready().take() {
            Some((key, made)) if key == device.key().as_u64() => made,
            _ => Self::new(device),
        }
    }

    fn new(device: &wgpu::Device) -> Self {
        rune::gpu::register_wgsl_compiler();
        let block = |size: u64| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        };
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampling = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let glass_layout = layout(
            "glass",
            &[
                block(GROUP_BYTES),
                texture(1),
                texture(2),
                texture(3),
                sampling(4),
                texture(5),
                texture(6),
            ],
        );
        let detail_layout = layout(
            "glass detail",
            &[block(GROUP_BYTES), sampling(4), texture(5)],
        );
        let step_layout = layout(
            "glass blur",
            &[block(STEP_BYTES), texture(1), texture(2), sampling(3)],
        );
        let module = |label, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let glass = module(
            "glass",
            [rune::render::CLIP_WGSL, include_str!("glass.wgsl")].concat(),
        );
        let blur = module("glass blur", include_str!("blur.wgsl").to_owned());
        let step = |entry| {
            let layout = (&blur, &step_layout);
            pipeline(device, layout, ["vs", entry], HALF_FLOAT, false)
        };
        let stages = ["everywhere", "detail"];
        Self {
            glass: Vec::new(),
            down: step("down"),
            up: step("up"),
            detail: pipeline(device, (&glass, &detail_layout), stages, DETAIL, false),
            glass_module: glass,
            glass_layout,
            detail_layout,
            step_layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("glass"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..wgpu::SamplerDescriptor::default()
            }),
        }
    }

    /// The pipeline that draws the glass into targets of `format`.
    fn glass(&self, format: wgpu::TextureFormat) -> Option<&wgpu::RenderPipeline> {
        self.glass
            .iter()
            .find_map(|(made, pipeline)| (*made == format).then_some(pipeline))
    }

    /// Makes that pipeline if there is none. A window and the layers in it can have different
    /// formats, so those used last are kept side by side.
    fn need(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.glass(format).is_some() {
            return;
        }
        if self.glass.len() >= FORMATS {
            self.glass.remove(0);
        }
        let layout = (&self.glass_module, &self.glass_layout);
        let made = pipeline(device, layout, ["vs", "fs"], format, true);
        self.glass.push((format, made));
    }

    /// A bind group of a step of the blur.
    fn reads(
        &self,
        device: &wgpu::Device,
        uniforms: &wgpu::Buffer,
        [source, base]: [&wgpu::TextureView; 2],
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass blur"),
            layout: &self.step_layout,
            entries: &[
                uniform(uniforms, STEP_BYTES),
                view(1, source),
                view(2, base),
                sampler(3, &self.sampler),
            ],
        })
    }

    /// The bind group of the look for detail.
    fn looks(
        &self,
        device: &wgpu::Device,
        uniforms: &wgpu::Buffer,
        page: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass detail"),
            layout: &self.detail_layout,
            entries: &[
                uniform(uniforms, GROUP_BYTES),
                sampler(4, &self.sampler),
                view(5, page),
            ],
        })
    }

    /// The bind group of the last draw. The window's picture is another one every time the window is
    /// resized, so this is not kept.
    fn shows(
        &self,
        device: &wgpu::Device,
        uniforms: &wgpu::Buffer,
        [sharp, frost, ambient, page, detail]: [&wgpu::TextureView; 5],
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass"),
            layout: &self.glass_layout,
            entries: &[
                uniform(uniforms, GROUP_BYTES),
                view(1, sharp),
                view(2, frost),
                view(3, ambient),
                sampler(4, &self.sampler),
                view(5, page),
                view(6, detail),
            ],
        })
    }
}

fn pipeline(
    device: &wgpu::Device,
    (module, layout): (&wgpu::ShaderModule, &wgpu::BindGroupLayout),
    [vertex, entry]: [&str; 2],
    format: wgpu::TextureFormat,
    over: bool,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: over.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: if over {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
pub(crate) mod screens {
    //! The shader's own functions, run in a compute pass.

    use rune::render::Gpu;

    use super::*;
    use crate::shape::{Body, union};

    const POINTS: usize = 4096;
    const PROBE: &str = "
@group(1) @binding(0) var<storage, read_write> cells: array<vec4<f32>>;
@compute @workgroup_size(64) fn outline(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = field(cells[id.x].xy);
    cells[id.x] = vec4(f.d, f.n, 0.0);
}
@compute @workgroup_size(64) fn mixture(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = cells[id.x].xy;
    let f = field(p);
    cells[id.x] = vec4(matter(p).tone.r, toward_light(f.n), f.d, 0.0);
}
@compute @workgroup_size(64) fn mirror(@builtin(global_invocation_id) id: vec3<u32>) {
    cells[id.x] = vec4(mirrored(cells[id.x].xy), 0.0, 0.0);
}
@compute @workgroup_size(64) fn lens(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = cells[id.x];
    var m = Matter();
    m.fx.y = 1.0;
    m.half = c.y;
    m.round = c.z;
    m.swell = c.w;
    cells[id.x] = vec4(shift_at(c.x, m), shoulder(m), 0.0, 0.0);
}
@compute @workgroup_size(64) fn landing(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = cells[id.x].xy;
    let f = field(p);
    cells[id.x] = vec4(p + pull(f, matter(p)) * cells[id.x].z, f.d, 0.0);
}
";

    fn bytes(values: &[f32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// One of the entry points above, ready to run many times.
    pub(crate) struct Kernel<'a> {
        gpu: &'a Gpu,
        layouts: [wgpu::BindGroupLayout; 2],
        pipeline: wgpu::ComputePipeline,
    }

    pub(crate) fn kernel<'a>(gpu: &'a Gpu, entry: &str) -> Kernel<'a> {
        rune::gpu::register_wgsl_compiler();
        let device = &gpu.device;
        let source = [rune::render::CLIP_WGSL, include_str!("glass.wgsl"), PROBE].concat();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = |ty| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            })
        };
        let layouts = [
            layout(wgpu::BufferBindingType::Uniform),
            layout(wgpu::BufferBindingType::Storage { read_only: false }),
        ];
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layouts[0]), Some(&layouts[1])],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&layout),
            module: &module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        Kernel {
            gpu,
            layouts,
            pipeline,
        }
    }

    /// Runs the kernel over the cells.
    fn compute(kernel: &Kernel<'_>, uniforms: &[f32], cells: &[[f32; 4]]) -> Vec<[f32; 4]> {
        let (device, queue) = (&kernel.gpu.device, &kernel.gpu.queue);
        let size = cells.len() as u64 * 16;
        let buffer = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let block = buffer(GROUP_BYTES, wgpu::BufferUsages::UNIFORM);
        let work = buffer(
            size,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        );
        let back = buffer(size, wgpu::BufferUsages::MAP_READ);
        queue.write_buffer(&block, 0, &bytes(uniforms));
        queue.write_buffer(&work, 0, &bytes(cells.as_flattened()));
        let group = |index: usize, buffer: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &kernel.layouts[index],
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            })
        };
        let (first, second) = (group(0, &block), group(1, &work));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&kernel.pipeline);
            pass.set_bind_group(0, &first, &[]);
            pass.set_bind_group(1, &second, &[]);
            pass.dispatch_workgroups(u32::try_from(cells.len().div_ceil(64)).unwrap(), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&work, 0, &back, 0, size);
        queue.submit([encoder.finish()]);
        back.slice(..)
            .map_async(wgpu::MapMode::Read, Result::unwrap);
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let view = back.slice(..).get_mapped_range().unwrap();
        view.as_chunks::<4>()
            .0
            .iter()
            .map(|v| f32::from_le_bytes(*v))
            .collect::<Vec<_>>()
            .as_chunks::<4>()
            .0
            .to_vec()
    }

    fn uniforms(scale: f32, liquid: f32, bodies: &[Body]) -> Vec<f32> {
        let mut out = vec![0.0; HEAD_FLOATS + SHAPE_FLOATS * MAX_PIECES];
        out[8] = scale;
        out[9] = f32::from(u8::try_from(bodies.len()).unwrap());
        out[17] = liquid;
        let (slots, _) = out[HEAD_FLOATS..].as_chunks_mut::<SHAPE_FLOATS>();
        for (body, out) in bodies.iter().zip(slots) {
            out[..2].copy_from_slice(&body.centre);
            out[2..4].copy_from_slice(&body.half);
            out[4..8].copy_from_slice(&body.radii);
            out[16] = body.reach;
            out[17] = 1.0;
        }
        out
    }

    #[test]
    fn the_first_window_takes_what_was_made_before_it() {
        let [Some(gpu), Some(other)] = [Gpu::test_headless(), Gpu::test_headless()] else {
            return;
        };
        let window = wgpu::TextureFormat::Bgra8Unorm;
        warm(&gpu.device);
        assert!(Pipelines::of(&gpu.device).glass(window).is_some());
        assert!(ready().is_none(), "it is kept alive for nobody");
        // On another device it is of no use, and must not wait for one that never comes.
        warm(&gpu.device);
        assert!(Pipelines::of(&other.device).glass(window).is_none());
        assert!(ready().is_none());
        warm(&gpu.device);
        cool();
        assert!(ready().is_none());
    }

    /// Solid glass with neither rim nor lens is all that nothing can be seen through.
    #[test]
    fn the_blur_is_made_wherever_a_pixel_shows_it() {
        let solid = Shape {
            tone: [0.0, 0.0, 0.0, 1.0],
            fx: [0.0, 1.0, 0.0, 0.0],
            ..Shape::default()
        };
        let plain = Style {
            lens: 0.0,
            liquid: 0.0,
            rim: 0.0,
            shadow: 1.0,
            border: 1.0,
            frost: 8.0,
            around: 8.0,
        };
        let shows = |shape: Shape, style: Style| {
            shows_frost(&Draw {
                slot: 0,
                shapes: vec![solid, shape],
                style,
                asks: Vec::new(),
            })
        };
        assert!(!shows(solid, plain));
        let mut thin = solid;
        thin.tone[3] = 0.95;
        let mut coming = solid;
        coming.fx[1] = 0.5;
        assert!(shows(thin, plain) && shows(coming, plain));
        assert!(shows(solid, Style { lens: 0.1, ..plain }));
        assert!(shows(solid, Style { rim: 0.1, ..plain }));
    }

    #[test]
    fn groups_get_textures_of_about_their_own_size() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let area = |[w, h]: [u32; 2]| w * h;
        // A wide group, a tall one, two small ones, and more shapes than there are sets.
        let all = [
            [224, 64],
            [64, 160],
            [64, 64],
            [32, 64],
            [480, 32],
            [32, 480],
        ];
        for count in 1..=all.len() {
            let mut sets = Vec::new();
            let mut found = Vec::new();
            for _ in 0..3 * IDLE_FRAMES {
                age(&mut sets);
                found.clear();
                for &size in &all[..count] {
                    let set = fitting(&mut sets, &gpu.device, size, size).unwrap();
                    assert!(set.size[0] >= size[0] && set.size[1] >= size[1]);
                    found.push((size, set.size));
                    assert!(sets.len() <= SETS);
                }
            }
            for &(size, given) in &found {
                let own = area(given) <= 2 * area(size);
                assert!(count > SETS || own, "{given:?} for {size:?}");
            }
        }
    }

    /// One frame for each size, as while a window is resized.
    #[test]
    fn textures_of_passed_sizes_do_not_add_up() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let mut sets = Vec::new();
        for step in 1..60 {
            age(&mut sets);
            let size = [step * ROOM; 2];
            fitting(&mut sets, &gpu.device, size, [4096; 2]).unwrap();
            assert!(sets.len() <= 2, "{} sets at {size:?}", sets.len());
        }
    }

    #[test]
    fn room_for_many_groups_goes_when_they_do() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let renderer = rune::render::Renderer::new(&gpu.device, wgpu::TextureFormat::Bgra8Unorm);
        let key = renderer.device_key();
        let mut painter = Painter::default();
        let room = |painter: &Painter| painter.uniforms.as_ref().map_or(0, |all| all.held.len());
        for (groups, wanted) in [(9, 16), (3, 4), (0, 0), (1, 1)] {
            for _ in 0..=IDLE_FRAMES {
                painter.meet(key);
                painter.begin(&gpu.device, groups);
                assert!(room(&painter) >= groups);
            }
            assert_eq!(room(&painter), wanted);
        }
    }

    #[test]
    fn what_the_card_has_is_not_sent_again() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let mut all = Uniforms::new(&gpu.device, 2);
        let mut put = |index: usize, value: f32| {
            let mut block = bytes(&[value; 4]);
            all.put(&gpu.queue, index, &mut block)
        };
        assert!(put(0, 1.0) && put(1, 1.0));
        assert!(!put(0, 1.0) && !put(1, 1.0));
        // One group that moves says nothing about the other.
        assert!(put(0, 2.0) && !put(1, 1.0) && !put(0, 2.0));
        assert!(
            put(0, 1.0),
            "it is what it was once, and not what lies there"
        );
        assert!(!put(2, 1.0), "there is no room for it");
    }

    #[test]
    fn a_window_and_its_layers_keep_their_pipelines() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let window = wgpu::TextureFormat::Bgra8Unorm;
        let mut pipelines = Pipelines::new(&gpu.device);
        pipelines.need(&gpu.device, window);
        pipelines.need(&gpu.device, HALF_FLOAT);
        let formats = |pipelines: &Pipelines| -> Vec<_> {
            pipelines.glass.iter().map(|(format, _)| *format).collect()
        };
        for format in [window, HALF_FLOAT, window] {
            pipelines.need(&gpu.device, format);
            assert_eq!(formats(&pipelines), [window, HALF_FLOAT]);
        }
        for format in [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Bgra8UnormSrgb,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ] {
            pipelines.need(&gpu.device, format);
            assert!(pipelines.glass(format).is_some() && pipelines.glass.len() <= FORMATS);
        }
    }

    /// Numbers from 0 to 1 that look random and are the same in every run.
    fn numbers() -> impl FnMut() -> f32 {
        let mut state = 0x2545_F491_u32;
        move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            f32::from(u16::try_from(state >> 16).unwrap()) / 65535.0
        }
    }

    #[test]
    fn the_shader_draws_the_outline_that_shape_describes() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let outline = kernel(&gpu, "outline");
        let mut next = numbers();
        // The last are a crowd, in which more pairs fill one point than the shader keeps in mind.
        for (count, wide) in [1, 2, 3, 5, MAX_PIECES]
            .map(|count| (count, 500.0))
            .into_iter()
            .chain([(MAX_PIECES, 160.0)])
        {
            let bodies: Vec<Body> = (0..count)
                .map(|_| Body {
                    centre: [next() * wide, next() * 0.6 * wide],
                    half: [20.0 + next() * 80.0, 20.0 + next() * 40.0],
                    radii: [(); 4].map(|()| next() * 50.0),
                    reach: next() * 90.0,
                })
                .collect();
            let points: Vec<[f32; 4]> = (0..POINTS)
                .map(|_| [next() * 600.0 - 50.0, next() * 400.0 - 50.0, 0.0, 0.0])
                .collect();
            let drawn = compute(&outline, &uniforms(2.0, 0.0, &bodies), &points);
            for (p, f) in points.iter().zip(&drawn) {
                let expected = union([p[0], p[1]], &bodies).unwrap().distance;
                assert!(
                    (f[0] - expected).abs() < 0.02,
                    "{count} pieces at {p:?}: {} drawn, {expected} described",
                    f[0]
                );
            }
        }
    }

    /// Points down the line at `x`, a tenth of a pixel apart, with what the mixture is there: tone,
    /// how far it faces the light, distance. The last body has a tone of 1 and the others of 0.
    fn down(gpu: &Gpu, bodies: &[Body], x: f32, from: f32, to: f32) -> Vec<[f32; 4]> {
        let mut uniforms = uniforms(1.0, 1.0, bodies);
        uniforms[HEAD_FLOATS + SHAPE_FLOATS * (bodies.len() - 1) + 8] = 1.0;
        let points: Vec<[f32; 4]> = (0..u16::MAX)
            .map(|i| from + f32::from(i) * 0.1)
            .take_while(|y| *y < to)
            .map(|y| [x, y, 0.0, 0.0])
            .collect();
        compute(&kernel(gpu, "mixture"), &uniforms, &points)
    }

    /// The most that one of its numbers changes from one point of a line to the next.
    fn step(line: &[[f32; 4]], which: usize) -> f32 {
        let steps = line.array_windows::<2>();
        steps
            .map(|[a, b]| (a[which] - b[which]).abs())
            .fold(0.0, f32::max)
    }

    /// Three drops leave a button upward, one after the other. The last has hardly begun to come,
    /// so it hides behind the button with a reach of nearly nothing.
    #[test]
    fn a_drop_that_only_begins_leaves_the_soft_edge_of_the_others() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let drop = |y: f32, reach: f32| Body {
            centre: [0.0, y],
            half: [28.0; 2],
            radii: [28.0; 4],
            reach,
        };
        let button = Body {
            radii: [20.0; 4],
            ..drop(0.0, 0.0)
        };
        for beside in [0.0, 6.0, 12.0] {
            let before = [drop(-58.0, 22.0), drop(-80.0, 22.0), button];
            let after = [
                drop(-2.0, 0.6),
                drop(-58.0, 22.0),
                drop(-80.0, 22.0),
                button,
            ];
            let [before, after] = [
                down(&gpu, &before, beside, -50.0, 0.0),
                down(&gpu, &after, beside, -50.0, 0.0),
            ]
            .map(|line| step(&line, 0));
            assert!(before < 0.05, "{before}");
            assert!(after < 1.2 * before, "{after}, and {before} without it");
        }
    }

    #[test]
    fn light_fades_out_between_pieces_that_part() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let row = |y: f32| Body {
            centre: [0.0, y],
            half: [60.0, 28.0],
            radii: [28.0; 4],
            reach: 22.0,
        };
        for gap in [2.0, 4.0, 6.0] {
            let line = down(&gpu, &[row(0.0), row(56.0 + gap)], 0.0, 0.0, 56.0 + gap);
            let neck = line.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
            assert!(neck < 0.0, "no glass between them: {neck}");
            let jump = step(&line, 1);
            assert!(jump < 0.05, "the light changes by {jump} at once");
        }
    }

    /// The most that a step over the glass goes backwards in the picture behind it, as a share of
    /// the step, and where: 0 when no point is seen twice. Steps lead right, down and along the
    /// diagonal.
    pub(crate) fn worst_fold(
        landing: &Kernel<'_>,
        scale: f32,
        liquid: f32,
        bodies: &[Body],
    ) -> (f32, [f32; 2]) {
        const STEP: f32 = 0.75;
        let edge = |axis: usize, side: f32| {
            bodies
                .iter()
                .map(|b| side * b.centre[axis] + b.half[axis])
                .fold(f32::MIN, f32::max)
        };
        let count = |axis| {
            let length = edge(axis, 1.0) + edge(axis, -1.0);
            (0..u16::MAX)
                .take_while(|&i| f32::from(i) * STEP < length)
                .count()
        };
        let (wide, tall) = (count(0), count(1));
        let points: Vec<[f32; 4]> = (0..wide * tall)
            .map(|i| {
                let at = |steps: usize| f32::from(u16::try_from(steps).unwrap()) * STEP;
                // The farthest of the five taps, which spread the colours.
                [
                    at(i % wide) - edge(0, -1.0),
                    at(i / wide) - edge(1, -1.0),
                    1.07,
                    0.0,
                ]
            })
            .collect();
        let found = compute(landing, &uniforms(scale, liquid, bodies), &points);
        let mut worst = (0.0_f32, [0.0; 2]);
        for (i, (p, from)) in points.iter().zip(&found).enumerate() {
            for (x, y) in [(1, 0), (0, 1), (1, 1)] {
                if i % wide + x >= wide || i / wide + y >= tall {
                    continue;
                }
                let (q, to) = (points[i + y * wide + x], found[i + y * wide + x]);
                if from[2] > 0.0 || to[2] > 0.0 {
                    continue;
                }
                let step = [q[0] - p[0], q[1] - p[1]];
                let along = (to[0] - from[0]) * step[0] + (to[1] - from[1]) * step[1];
                let share = along / (step[0] * step[0] + step[1] * step[1]);
                if -share > worst.0 {
                    worst = (-share, [p[0], p[1]]);
                }
            }
        }
        worst
    }

    fn body(x: f32, half: [f32; 2], radius: f32, reach: f32) -> Body {
        Body {
            centre: [x, 0.0],
            half,
            radii: [radius; 4],
            reach,
        }
    }

    /// The largest distance in the picture between what two points of the glass show that are
    /// `step` pixels apart, right or down, and where.
    pub(crate) fn worst_stretch(
        landing: &Kernel<'_>,
        (scale, liquid): (f32, f32),
        bodies: &[Body],
        step: f32,
        around: [f32; 4],
    ) -> (f32, [f32; 2]) {
        const SIDE: u16 = 160;
        let points: Vec<[f32; 4]> = (0..SIDE)
            .flat_map(|y| (0..SIDE).map(move |x| [f32::from(x), f32::from(y)]))
            .flat_map(|[x, y]| {
                let at = [
                    around[0] + around[2] * x / f32::from(SIDE),
                    around[1] + around[3] * y / f32::from(SIDE),
                ];
                [[0.0, 0.0], [step, 0.0], [0.0, step]]
                    .map(|by| [at[0] + by[0], at[1] + by[1], 1.0, 0.0])
            })
            .collect();
        let found = compute(landing, &uniforms(scale, liquid, bodies), &points);
        let mut worst = (0.0_f32, [0.0; 2]);
        for (points, found) in points.chunks(3).zip(found.chunks(3)) {
            let (Some(from), Some(p)) = (found.first(), points.first()) else {
                continue;
            };
            for to in found.iter().skip(1) {
                let apart = (to[0] - from[0]).hypot(to[1] - from[1]);
                if from[2] <= 0.0 && to[2] <= 0.0 && apart > worst.0 {
                    worst = (apart, [p[0], p[1]]);
                }
            }
        }
        worst
    }

    #[test]
    fn frosted_glass_shows_no_point_of_the_picture_twice() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let landing = kernel(&gpu, "landing");
        for (half, radius) in [
            ([32.0, 48.0], 32.0),
            ([64.0, 48.0], 28.0),
            ([64.0, 48.0], 48.0),
            // Pressed, with tight corners.
            ([71.0, 53.0], 20.0),
            ([200.0, 32.0], 32.0),
            ([24.0, 24.0], 24.0),
            ([20.0, 20.0], 20.0),
            ([98.0, 138.0], 24.0),
        ] {
            for scale in [1.0, 1.6, 2.0] {
                let half = half.map(|v: f32| v * scale);
                let (fold, at) = worst_fold(
                    &landing,
                    scale,
                    0.0,
                    &[body(0.0, half, radius * scale, 0.0)],
                );
                assert!(fold <= 0.0, "{half:?} folds by {fold} at {at:?}");
            }
        }
    }

    /// Pieces of any size, how round they are, and how hard they are pressed: how far a point
    /// inside takes the picture from, and how deep the rim is.
    fn lenses(gpu: &Gpu, scale: f32, liquid: f32) -> Vec<([f32; 4], [f32; 2])> {
        let mut next = numbers();
        let cells: Vec<[f32; 4]> = (0..POINTS)
            .map(|_| {
                let half = (4.0 + next() * 156.0) * scale;
                [next() * half, half, half * (0.1 + 0.9 * next()), next()]
            })
            .collect();
        let found = compute(&kernel(gpu, "lens"), &uniforms(scale, liquid, &[]), &cells);
        let found = found.iter().map(|&[far, depth, ..]| [far, depth]);
        cells.into_iter().zip(found).collect()
    }

    /// Where the lens looks past what was copied it sees the page the other way round, and never one
    /// place of it for a whole stretch.
    #[test]
    fn past_its_end_the_page_is_seen_in_a_mirror() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let (lo, hi) = ([10.0, -20.0], [130.0, 60.0]);
        let mut uniforms = uniforms(1.0, 1.0, &[]);
        uniforms[28..30].copy_from_slice(&lo);
        uniforms[30..32].copy_from_slice(&hi);
        let cells: Vec<[f32; 4]> = (0..240_u8)
            .map(|i| [f32::from(i) - 50.0, 80.0 - f32::from(i) * 0.5, 0.0, 0.0])
            .collect();
        let found = compute(&kernel(&gpu, "mirror"), &uniforms, &cells);
        for (from, to) in cells.iter().zip(&found) {
            for axis in 0..2 {
                let (v, lo, hi) = (from[axis], lo[axis], hi[axis]);
                let expected = if v < lo {
                    2.0 * lo - v
                } else if v > hi {
                    2.0 * hi - v
                } else {
                    v
                };
                assert!((to[axis] - expected).abs() < 1e-3, "{from:?} to {to:?}");
            }
        }
    }

    /// The rim takes the picture from across the piece and out on the other side. A group reads no
    /// farther around its pieces than their bleed. The colours lie up to a fourteenth farther
    /// apart, and a pixel covers a stretch of the picture.
    #[test]
    fn a_lens_looks_no_farther_out_than_the_bleed() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let kernel = kernel(&gpu, "lens");
        for (scale, liquid) in [(1.0, 0.5), (1.0, 1.0), (1.6, 1.5), (1.0, 2.0), (3.0, 2.0)] {
            let cells: Vec<[f32; 4]> = (4..=320_u16)
                .map(|quarters| f32::from(quarters) * 0.25 * scale)
                .map(|half| [0.0, half, half, 1.0])
                .collect();
            let found = compute(&kernel, &uniforms(scale, liquid, &[]), &cells);
            for ([_, half, ..], [far, ..]) in cells.into_iter().zip(found) {
                let out = (1.2 * far - 2.0 * half) / scale;
                assert!(out < BLEED, "{out} at {half}, {scale} and {liquid}");
            }
        }
    }

    #[test]
    fn the_lens_leaves_the_middle_flat() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        for (scale, liquid) in [(1.0, 0.0), (1.6, 0.5), (1.0, 1.0), (2.0, 1.0), (1.6, 2.0)] {
            for ([inside, half, ..], [far, depth]) in lenses(&gpu, scale, liquid) {
                assert!(depth <= 0.85 * half + 1e-3, "{depth} in {half}");
                assert!(inside < depth || far <= 0.0, "{far} at {inside} of {depth}");
            }
        }
    }

    #[test]
    fn frosted_glass_pulls_and_liquid_glass_turns_the_picture_round() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        for scale in [1.0, 1.6] {
            for ([inside, ..], [far, depth]) in lenses(&gpu, scale, 0.0) {
                assert!(
                    inside + far <= depth.max(inside) + 1e-2,
                    "past the shoulder"
                );
                assert!(
                    inside > 0.1 * depth || far > 0.4 * depth,
                    "{far} of {depth}"
                );
            }
            for ([inside, half, _, press], [far, depth]) in lenses(&gpu, scale, 1.0) {
                // At the edge the picture comes from beyond the shoulder, and past the middle of the
                // shoulder it is nearly at its place.
                if inside < 0.02 * depth {
                    assert!(far > 1.5 * depth, "{far} of {depth}");
                }
                assert!(
                    inside < 0.5 * depth || far < 0.5 * depth,
                    "{far} at {inside} of {depth}"
                );
                assert!(press > 1.0 || depth <= 0.5 * half + 5.0 * scale, "{half}");
            }
        }
    }

    /// The bend of a bar as it was measured in Apple's film of its glass, in shares of the height of
    /// the bar: how far inside, and how far away the picture comes from.
    #[test]
    fn a_bar_bends_the_picture_as_apples_glass_does() {
        const FILM: [[f32; 2]; 6] = [
            [0.012, 0.42],
            [0.049, 0.24],
            [0.095, 0.127],
            [0.14, 0.061],
            [0.19, 0.022],
            [0.235, 0.004],
        ];
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let lens = kernel(&gpu, "lens");
        for (height, scale) in [(40.0, 1.0), (48.0, 1.0), (48.0, 2.0), (36.0, 1.5)] {
            let (high, half) = (height * scale, height * scale * 0.5);
            let cells = FILM.map(|[inside, _]| [inside * high, half, half, 0.0]);
            let found = compute(&lens, &uniforms(scale, 1.0, &[]), &cells);
            for ([inside, expected], [far, ..]) in FILM.into_iter().zip(found) {
                let far = far / high;
                assert!(
                    (far - expected).abs() < 0.05,
                    "{far} at {inside} of {height}, and not {expected}"
                );
            }
        }
        // A panel four times as high has a rim 1.68 times as deep that reaches 1.52 times as far.
        let cells = [48.0, 199.0].map(|height| [0.0, height * 0.5, 24.0, 0.0]);
        let found = compute(&lens, &uniforms(1.0, 1.0, &[]), &cells);
        let [bar, panel] = [found[0], found[1]];
        let [far, depth] = [panel[0] / bar[0], panel[1] / bar[1]];
        assert!(
            (1.4..1.85).contains(&far) && (1.5..1.85).contains(&depth),
            "{far} {depth}"
        );
    }

    #[test]
    fn a_press_makes_the_drop_thicker() {
        let Some(gpu) = Gpu::test_headless() else {
            return;
        };
        let lens = kernel(&gpu, "lens");
        let cells: Vec<[f32; 4]> = [0.0, 0.5, 1.0]
            .map(|press| [2.0, 48.0, 32.0, press])
            .to_vec();
        let found = compute(&lens, &uniforms(1.0, 1.0, &[]), &cells);
        let [rest, half, full] = [0, 1, 2].map(|i: usize| found[i][0]);
        assert!(
            half > 1.1 * rest && full > 1.1 * half,
            "{rest} {half} {full}"
        );
    }
}
