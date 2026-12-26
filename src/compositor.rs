//! The connection to Rune's frame.

use std::fmt;

use rune::compose::{CacheTrim, Compositor, CpuEffectSite, CpuFrame, EffectSlot, Frame};
use rune::render::{EffectPhase, EffectSite};
use rune::wgpu;

use crate::cpu;
use crate::group::{GROUP, PIECE};
use crate::piece::Area;
use crate::render::{self, Draw, Painter};
use crate::stage::{Laid, Stage, Surface};

/// Draws the glass of a window. Give it to `App::compositor`.
///
/// ```no_run
/// # use rune::{App, AppSpec, Cx, El, el};
/// # use rusty_glass::{GlassCompositor, Stage};
/// # #[derive(Default)]
/// # struct State { glass: Stage }
/// # fn view(_: &State, _: &mut Cx<State>) -> El { el() }
/// App::new(AppSpec::new("Player", (800.0, 600.0), State::default, view))
///     .compositor(GlassCompositor::new(|state: &State| &state.glass))
///     .run();
/// ```
pub struct GlassCompositor<S> {
    stage: fn(&S) -> &Stage,
    pass: GlassPass,
}

impl<S> fmt::Debug for GlassCompositor<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlassCompositor")
            .field("pass", &self.pass)
            .finish_non_exhaustive()
    }
}

impl<S> GlassCompositor<S> {
    /// `stage` finds the window's stage in its state.
    pub fn new(stage: fn(&S) -> &Stage) -> Self {
        Self {
            stage,
            pass: GlassPass::default(),
        }
    }
}

impl<S: 'static> Compositor<S> for GlassCompositor<S> {
    fn render(&mut self, frame: &mut Frame<'_, S>) {
        let clear = frame.rt.clear_color();
        let (device, queue) = (frame.device, frame.queue);
        frame.prepare_ui();
        let stage = (self.stage)(&frame.rt.state).clone();
        self.pass.begin(&stage, frame);
        let pass = &mut self.pass;
        frame
            .ui
            .draw_with_backdrop(frame.encoder, frame.target, clear, &mut |phase, site| {
                pass.hook(device, queue, phase, site);
            });
    }

    fn supports_cpu(&self) -> bool {
        true
    }

    fn render_cpu(&mut self, frame: &mut CpuFrame<'_, S>) {
        let stage = (self.stage)(&frame.rt.state).clone();
        self.pass.begin_cpu(&stage, frame);
        // Every slot that is not glass stays empty here, so glass alone decides.
        if self.pass.same_as_painted() {
            frame.effects_unchanged();
        }
        let pass = &self.pass;
        // If something else in the frame needs the card, Rune keeps that answer and waits for it.
        let painted = frame.draw_ui_with(&mut |site| {
            pass.hook_cpu(site);
        });
        self.pass.painted = painted.is_ok();
    }

    fn animating(&self) -> bool {
        self.pass.animating()
    }

    fn release_gpu(&mut self) {
        self.pass.release_gpu();
    }

    fn trim_caches(&mut self, trim: CacheTrim) -> bool {
        self.pass.trim_caches(trim)
    }
}

/// The glass of a window for an app that has a compositor of its own.
///
/// In its `render`, after `Frame::prepare_ui`, call [`begin`](Self::begin) once, and
/// [`hook`](Self::hook) in the hook of `Renderer::draw_with_backdrop`. Its `animating`,
/// `release_gpu` and `trim_caches` pass on to the methods here.
///
/// So that the window can open before there is a device, it says yes in `supports_cpu` and calls
/// [`begin_cpu`](Self::begin_cpu) and [`hook_cpu`](Self::hook_cpu) in `render_cpu`.
///
/// ```no_run
/// use rune::compose::{CacheTrim, Compositor, Frame};
/// use rusty_glass::{GlassPass, Stage};
///
/// struct App { glass: Stage }
///
/// #[derive(Default)]
/// struct Mine { glass: GlassPass }
///
/// impl Compositor<App> for Mine {
///     fn render(&mut self, frame: &mut Frame<'_, App>) {
///         let clear = frame.rt.clear_color();
///         let (device, queue) = (frame.device, frame.queue);
///         frame.prepare_ui();
///         let stage = frame.rt.state.glass.clone();
///         self.glass.begin(&stage, frame);
///         let glass = &mut self.glass;
///         frame.ui.draw_with_backdrop(frame.encoder, frame.target, clear, &mut |phase, site| {
///             if !glass.hook(device, queue, phase, site) {
///                 // A slot of the app's own.
///             }
///         });
///     }
///
///     fn animating(&self) -> bool {
///         self.glass.animating()
///     }
///
///     fn release_gpu(&mut self) {
///         self.glass.release_gpu();
///     }
///
///     fn trim_caches(&mut self, trim: CacheTrim) -> bool {
///         self.glass.trim_caches(trim)
///     }
/// }
/// ```
#[derive(Default)]
pub struct GlassPass {
    painter: Painter,
    draws: Vec<Draw>,
    /// Whether the stage still moved in the last frame. A copy, because a stage may not go to
    /// another thread, and a second window over the same state asks that of its compositor. Only a
    /// frame sets anything off, so the copy is never behind.
    moving: bool,
    /// Whether the last frame was painted here without a card, and whether this one is the same.
    painted: bool,
    same: bool,
}

impl fmt::Debug for GlassPass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlassPass")
            .field("groups", &self.draws.len())
            .finish_non_exhaustive()
    }
}

impl GlassPass {
    /// Reads where the glass was laid out, and moves it on.
    pub fn begin<S: 'static>(&mut self, stage: &Stage, frame: &Frame<'_, S>) {
        self.painter.meet(frame.device_key());
        self.painted = false;
        let (written, asks) = stage.asks();
        let found = self.painter.meter.begin(frame.device, written, asks);
        stage.found(&found);
        self.place(stage, frame.effect_slots(), frame.dt);
        self.painter.begin(frame.device, self.draws.len());
    }

    /// The same for a frame that is painted without a graphics card.
    pub fn begin_cpu<S: 'static>(&mut self, stage: &Stage, frame: &CpuFrame<'_, S>) {
        self.place(stage, frame.effect_slots(), frame.dt);
    }

    fn place<'a>(&mut self, stage: &Stage, slots: impl Iterator<Item = EffectSlot<'a>>, dt: f64) {
        let mut surfaces = Vec::new();
        let mut laid = Vec::new();
        let mut scale = 1.0;
        for slot in slots {
            let [group, piece, ..] = slot.data.map(f32::to_bits);
            match slot.mark {
                GROUP => {
                    scale = slot.scale;
                    // Its container begins as far inside of it as it reaches out.
                    let [_, wide, high, _] = slot.data;
                    surfaces.push(Surface {
                        slot: slot.index,
                        group,
                        corner: [
                            slot.rect[0] / slot.scale + wide,
                            slot.rect[1] / slot.scale + high,
                        ],
                    });
                }
                PIECE => laid.push(Laid {
                    group,
                    piece,
                    area: area(&slot),
                    radii: slot.instance.radii.map(|radius| radius / slot.scale),
                }),
                _ => {}
            }
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "seconds between two frames"
        )]
        let dt = dt as f32;
        let draws = stage.frame(&surfaces, &laid, scale, dt);
        self.same = self.draws == draws;
        self.draws = draws;
        self.moving = stage.moving();
    }

    /// Paints the slot if it is glass, and returns whether it was.
    pub fn hook(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        phase: EffectPhase<'_, '_>,
        site: &EffectSite<'_>,
    ) -> bool {
        let found = self
            .draws
            .iter()
            .enumerate()
            .find(|(_, d)| d.slot == site.index && site.mark == GROUP);
        if let Some(draw) = found {
            self.painter.paint(device, queue, phase, site, draw);
        }
        site.mark == GROUP || site.mark == PIECE
    }

    /// Whether the glass of this frame is what the last one painted without a card. Then only what
    /// lies behind it can have changed, and Rune paints again no more than that.
    fn same_as_painted(&self) -> bool {
        self.painted && self.same
    }

    /// Paints the slot without a graphics card if it is glass, and returns whether it was.
    pub fn hook_cpu(&self, site: &mut CpuEffectSite<'_>) -> bool {
        if site.mark == GROUP
            && let Some(draw) = self.draws.iter().find(|d| d.slot == site.index)
        {
            cpu::paint(site, draw);
        }
        site.mark == GROUP || site.mark == PIECE
    }

    /// Whether something still moves and the window has to go on drawing.
    pub fn animating(&self) -> bool {
        self.moving || self.painter.meter.waits()
    }

    /// Bytes of GPU textures held now. Pipelines and uniforms come on top, a few kilobytes that do
    /// not grow with the window.
    pub fn texture_bytes(&self) -> u64 {
        self.painter.texture_bytes()
    }

    /// Drops everything made on the device.
    pub fn release_gpu(&mut self) {
        self.painter.release();
    }

    /// Drops the textures when the window is hidden or memory is short, and at any other time those
    /// that the last frame did not use. The next frame makes them again. Returns whether there were
    /// any.
    pub fn trim_caches(&mut self, trim: CacheTrim) -> bool {
        let all = matches!(
            trim,
            CacheTrim::Rest { all: true } | CacheTrim::MemoryWarning { .. }
        );
        self.painter.trim(all)
    }
}

/// What [`warm`] started. Keep it until the window is closed.
///
/// The first one that is dropped ends the work of all, and a later [`warm`] starts none.
#[derive(Debug)]
#[must_use = "dropped at once, it waits for the work it should have started early"]
pub struct Warming(());

impl Drop for Warming {
    /// Waits until nothing is being made any more. A program that ends while its driver still
    /// builds a pipeline can crash in the driver.
    fn drop(&mut self) {
        // It says whether everything ended in time. Nothing more can be done if not.
        let _ = rune::shutdown_gpu();
        render::cool();
    }
}

/// Starts a thread that makes the graphics device and every pipeline of the glass.
///
/// The window takes both when it opens. Call it first in `main`: while the program reads its files
/// the driver can already work, and no frame has to wait for a pipeline.
///
/// ```no_run
/// # fn read_settings() {}
/// # fn run() {}
/// // Kept to the end of `main`.
/// let _warming = rusty_glass::warm();
/// read_settings();
/// run();
/// ```
///
/// The driver keeps what it built on disk, by the text of the shaders. A cold start is one after
/// an update of the driver or of the glass, not after every new build of the program.
pub fn warm() -> Warming {
    rune::warm_gpu_with(wgpu::Features::empty(), render::warm);
    Warming(())
}

fn area(slot: &EffectSlot<'_>) -> Area {
    let [x, y, w, h] = slot.rect.map(|v| v / slot.scale);
    let half = [w * 0.5, h * 0.5];
    Area {
        centre: [x + half[0], y + half[1]],
        half,
    }
}
