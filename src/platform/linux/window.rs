//! Wallpaper surfaces on Wayland, one per monitor, with OpenGL ES.
use crate::{
    audio::Listener,
    load::{Guard, Meter, Reason},
    gfx::{Gfx, View},
    scene::{Action, Paint, Quad, Scene, stamp},
};
use super::{Res, covered::{self, Windows}, icons::{self, Icon}};
use khronos_egl as egl;
use crate::config::{Status, Config, config_file, wallpaper_dir};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            EventLoop, LoopHandle,
            timer::{TimeoutAction, Timer},
        },
        calloop_wayland_source::WaylandSource,
        protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        pointer::{PointerEvent, PointerEventKind, PointerHandler, cursor_shape::CursorShapeManager},
    },
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
    },
};
use std::{
    process::Command,
    time::{Duration, Instant, SystemTime},
};
use wayland_client::{
    Connection, Proxy, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_pointer, wl_seat, wl_surface},
};
use wayland_egl::WlEglSurface;


const LEFT: u32 = 0x110;
/// Enough to see the longest reaction to a click in full.
const AWAKE: Duration = Duration::from_secs(30);
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

struct Egl {
    api: egl::Instance<egl::Static>,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
}

impl Egl {
    fn new(conn: &Connection) -> Res<Self> {
        let api = egl::Instance::new(egl::Static);
        const PLATFORM_WAYLAND: egl::Enum = 0x31D8;
        let native = conn.backend().display_ptr() as *mut _;
        let display = unsafe { api.get_platform_display(PLATFORM_WAYLAND, native, &[egl::ATTRIB_NONE])? };
        api.initialize(display)?;
        api.bind_api(egl::OPENGL_ES_API)?;
        #[rustfmt::skip]
        let want = [
            egl::SURFACE_TYPE, egl::WINDOW_BIT, egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT,
            egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::NONE,
        ];
        let config = api.choose_first_config(display, &want)?.ok_or(tr!("the graphics card does not offer OpenGL ES 3"))?;
        let context = api.create_context(display, config, None, &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE])?;
        api.make_current(display, None, None, Some(context))?;
        Ok(Egl { api, display, config, context })
    }

    fn gfx(&self) -> Result<Gfx, String> {
        let load = |s: &str| self.api.get_proc_address(s).map_or(std::ptr::null(), |f| f as *const _);
        Gfx::new(unsafe { glow::Context::from_loader_function(load) }.into())
    }
}

/// Draws without opening windows.
pub fn offscreen<T>(draw: impl FnOnce(&mut Gfx) -> Result<T, String>) -> Res<T> {
    let egl = Egl::new(&Connection::connect_to_env()?)?;
    Ok(draw(&mut egl.gfx()?)?)
}

struct Screen {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    target: Option<(egl::Surface, WlEglSurface)>,
    /// In points; in pixels it is this times `scale`.
    size: [f32; 2],
    scale: i32,
    icons: bool,
    /// The compositor already showed the previous frame.
    ready: bool,
    /// Covered by windows; it is still drawn once so there is something to show.
    covered: bool,
    drawn: bool,
}

impl Screen {
    fn pixels(&self) -> [f32; 2] {
        self.size.map(|v| v * self.scale as f32)
    }

    fn wants_frame(&self) -> bool {
        self.ready && !(self.covered && self.drawn)
    }
}

pub struct App {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    cursors: Option<CursorShapeManager>,
    pointer: Option<(wl_pointer::WlPointer, Option<WpCursorShapeDeviceV1>)>,
    handle: LoopHandle<'static, App>,
    qh: QueueHandle<App>,
    // Screens are closed by hand in `close`, before `egl`.
    screens: Vec<Screen>,
    egl: Egl,
    gfx: Gfx,
    scene: Scene,
    tex: Vec<glow::Texture>,
    icons: Vec<Icon>,
    icon_tex: Vec<glow::Texture>,
    hover_icon: Option<usize>,
    last_click: Option<(usize, Instant)>,
    audio: Option<Listener>,
    config: Config,
    pub windows: Windows,
    guard: Guard,
    /// Paused on every monitor, because of a game or the load.
    paused: bool,
    scheduled: bool,
    /// Until when it stays awake after a click, even if the computer is busy.
    awake: Instant,
    last_tick: Instant,
    failed: bool,
}

pub fn run(config: Config) -> Res<()> {
    // Before loading anything: a change made while starting must not be lost.
    let started = stamp(&config_file());
    let scene_dir = wallpaper_dir(&config.wallpaper)?;
    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init(&conn)?;
    let qh: QueueHandle<App> = queue.handle();
    let mut events: EventLoop<App> = EventLoop::try_new()?;
    let handle = events.handle();
    WaylandSource::new(conn.clone(), queue).insert(handle.clone()).map_err(|e| e.error)?;

    let mut scene = Scene::load(&scene_dir)?;
    let egl = Egl::new(&conn)?;
    let mut gfx = egl.gfx()?;
    let tex = gfx.load(&mut scene)?;
    println!("vitral: wallpaper “{}”", scene.name);

    let mut app = App {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh)?,
        layer_shell: LayerShell::bind(&globals, &qh)
            .map_err(|_| tr!("this desktop does not allow wallpapers from other programs (wlr-layer-shell is missing; GNOME does not have it)"))?,
        cursors: CursorShapeManager::bind(&globals, &qh).ok(),
        pointer: None,
        handle: handle.clone(),
        qh,
        screens: Vec::new(),
        egl,
        gfx,
        scene,
        tex,
        icons: Vec::new(),
        icon_tex: Vec::new(),
        hover_icon: None,
        last_click: None,
        audio: config.music.then(Listener::start),
        config,
        windows: Windows::default(),
        guard: Guard::default(),
        paused: false,
        scheduled: false,
        awake: Instant::now(),
        last_tick: Instant::now(),
        failed: false,
    };
    covered::watch(&globals, &app.qh);
    app.load_icons();

    // Reload when the wallpaper changes, is edited, or desktop files move.
    let desktop = icons::desktop_dir();
    let watched = move |app: &App| {
        let scene = wallpaper_dir(&app.config.wallpaper).ok().and_then(|d| app.scene.edited(&d));
        [stamp(&config_file()), scene, stamp(&desktop)]
    };
    let mut before: [Option<SystemTime>; 3] = watched(&app);
    before[0] = started;
    let every = Duration::from_secs(1);
    let watch = move |_: Instant, _: &mut (), app: &mut App| {
        let now = watched(app);
        let wallpaper = app.config.wallpaper.clone();
        if now[..2] != before[..2] {
            if let Err(e) = app.reload(now[1] != before[1]) {
                eprintln!("vitral: staying as it was: {e}");
            }
        }
        if now[2] != before[2] {
            app.load_icons();
        }
        // The time from before reloading: whatever changes meanwhile is handled on the next round.
        before = now;
        if app.config.wallpaper != wallpaper {
            before[1] = watched(app)[1];
        }
        TimeoutAction::ToDuration(every)
    };
    handle.insert_source(Timer::from_duration(every), watch).map_err(|e| e.error)?;

    let mut meter = Meter::new();
    let every = Duration::from_secs(2);
    let measure = move |_: Instant, _: &mut (), app: &mut App| {
        let (cpu, gpu) = meter.sample();
        app.guard.step(cpu, gpu, &app.config);
        app.windows_changed();
        let pause = match app.guard.reason {
            _ if !app.paused => None,
            Some(Reason::Cpu) => Some("cpu".into()),
            Some(Reason::Gpu) => Some("gpu".into()),
            None => Some("game".into()),
        };
        let round = |v: Option<f32>| v.map(|v| v.round() as u32);
        Status { cpu: round(cpu), gpu: round(gpu), pause, pid: std::process::id() }.save();
        TimeoutAction::ToDuration(every)
    };
    handle.insert_source(Timer::from_duration(every), measure).map_err(|e| e.error)?;

    while !app.failed {
        events.dispatch(None, &mut app)?;
    }
    Err("the drawing surface was lost".into())
}

impl App {
    fn is_off(&self, output: &wl_output::WlOutput) -> bool {
        let name = self.outputs.info(output).and_then(|i| i.name);
        name.is_some_and(|n| self.config.disabled_monitors.contains(&n))
    }

    /// Applies the new settings without closing anything. If something is wrong, everything stays as it was.
    fn reload(&mut self, scene_edited: bool) -> Res<()> {
        let new = Config::load()?;
        crate::i18n::set(&new.language);
        if scene_edited || new.wallpaper != self.config.wallpaper {
            let mut scene = Scene::load(&wallpaper_dir(&new.wallpaper)?)?;
            let tex = self.gfx.load(&mut scene)?;
            std::mem::replace(&mut self.tex, tex).into_iter().for_each(|t| self.gfx.delete(t));
            println!("vitral: wallpaper “{}”", scene.name);
            self.scene = scene;
        }
        let old = std::mem::replace(&mut self.config, new);
        if !self.config.pause_on_load {
            self.guard = Guard::default();
        }
        if self.config.icons != old.icons {
            self.load_icons();
        }
        for output in self.outputs.outputs().collect::<Vec<_>>() {
            match self.screens.iter().position(|s| s.output == output) {
                Some(i) if self.is_off(&output) => self.close(i),
                None => self.open(output),
                _ => {}
            }
        }
        for i in 0..self.screens.len() {
            self.set_input_region(i);
            // So a covered monitor also shows the change.
            self.screens[i].drawn = false;
        }
        self.windows_changed();
        Ok(())
    }

    fn load_icons(&mut self) {
        let mut icons = if self.config.icons { icons::load() } else { Vec::new() };
        self.icon_tex.drain(..).for_each(|t| self.gfx.delete(t));
        for icon in &mut icons {
            match self.gfx.upload(&icon.image, false) {
                Ok(t) => self.icon_tex.push(t),
                Err(e) => return eprintln!("vitral: icons: {e}"),
            }
            icon.image.data = Vec::new();
        }
        self.icons = icons;
        self.hover_icon = None;
        for i in 0..self.screens.len() {
            self.set_input_region(i);
        }
    }

    fn open(&mut self, output: wl_output::WlOutput) {
        let Some(info) = self.outputs.info(&output) else { return };
        if self.is_off(&output) {
            return;
        }
        let surface = self.compositor.create_surface(&self.qh);
        surface.set_buffer_scale(info.scale_factor);
        // Plasma puts its desktop in the background layer and raises it when clicked: it would cover vitral.
        let plasma = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
        let depth = if plasma { Layer::Bottom } else { Layer::Background };
        let layer = self.layer_shell.create_layer_surface(&self.qh, surface, depth, Some("vitral"), Some(&output));
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        let icons = info.logical_position == Some((0, 0));
        self.screens.push(Screen { output, layer, target: None, size: [0.; 2], scale: info.scale_factor, icons, ready: false, covered: false, drawn: false });
        self.windows_changed();
    }

    /// Stills covered monitors and wakes the uncovered ones.
    pub fn windows_changed(&mut self) {
        let game = self.config.pause_in_games && self.windows.fullscreen();
        self.paused = game || (self.guard.reason.is_some() && Instant::now() >= self.awake);
        // While paused it does not listen to music either.
        let listen = self.config.music && !self.paused;
        if listen != self.audio.is_some() {
            self.audio = listen.then(Listener::start);
        }
        for s in &mut self.screens {
            let info = self.outputs.info(&s.output);
            let area = info.and_then(|i| Some((i.logical_position?, i.logical_size?)));
            s.covered = self.paused || area.is_some_and(|((x, y), (w, h))| self.windows.covers([x, y, w, h]));
        }
        self.schedule();
    }

    fn close(&mut self, i: usize) {
        let s = self.screens.remove(i);
        if let Some((surface, _window)) = s.target {
            let _ = self.egl.api.make_current(self.egl.display, None, None, Some(self.egl.context));
            let _ = self.egl.api.destroy_surface(self.egl.display, surface);
        }
    }

    fn resize(&mut self, i: usize) -> Res<()> {
        let s = &mut self.screens[i];
        let [w, h] = s.pixels().map(|v| v as i32);
        if let Some((_, window)) = &s.target {
            window.resize(w, h, 0, 0);
        } else {
            let window = WlEglSurface::new(s.layer.wl_surface().id(), w, h)?;
            let Egl { api, display, config, context } = &self.egl;
            let surface = unsafe { api.create_window_surface(*display, *config, window.ptr() as *mut _, None)? };
            api.make_current(*display, Some(surface), Some(surface), Some(*context))?;
            // Frame callbacks set the pace, so swap_buffers never blocks.
            api.swap_interval(*display, 0)?;
            s.target = Some((surface, window));
        }
        let opaque = Region::new(&self.compositor)?;
        opaque.add(0, 0, w, h);
        s.layer.wl_surface().set_opaque_region(Some(opaque.wl_region()));
        s.ready = true;
        self.set_input_region(i);
        self.schedule();
        Ok(())
    }

    /// Only what is interactive takes the mouse; the rest goes to the desktop (right click, etc.).
    fn set_input_region(&self, i: usize) {
        let s = &self.screens[i];
        let Ok(region) = Region::new(&self.compositor) else { return };
        let view = View::cover(self.scene.size, s.size[0], s.size[1]);
        let icons = (0..if s.icons { self.icons.len() } else { 0 }).map(|n| icons::place(n, s.size[1]));
        for [x, y, w, h] in self.scene.hits().filter(|_| self.config.clicks).map(|r| view.to_screen(r)).chain(icons) {
            region.add(x as i32, y as i32, w as i32, h as i32);
        }
        s.layer.wl_surface().set_input_region(Some(region.wl_region()));
    }

    fn schedule(&mut self) {
        if self.scheduled || !self.screens.iter().any(Screen::wants_frame) {
            return;
        }
        self.scheduled = true;
        let timer = Timer::from_deadline(self.last_tick + Duration::from_secs(1) / self.config.fps);
        let tick = |_: Instant, _: &mut (), app: &mut App| {
            app.scheduled = false;
            if let Err(e) = app.tick() {
                eprintln!("vitral: {e}");
                app.failed = true;
            }
            TimeoutAction::Drop
        };
        self.handle.insert_source(timer, tick).expect("timer");
    }

    fn tick(&mut self) -> Res<()> {
        let dt = self.last_tick.elapsed().as_secs_f32().min(0.1);
        self.last_tick = Instant::now();
        let audio = self.audio.as_ref().map(Listener::get).unwrap_or_default();
        self.scene.update(dt, &audio);
        self.gfx.refresh(&mut self.scene, &mut self.tex)?;
        let mut quads = Vec::new();
        self.scene.draw(&audio, &mut quads);
        // With premultiplied alpha, darkening the color is enough.
        for q in &mut quads {
            q.color[..3].iter_mut().for_each(|c| *c *= self.config.brightness);
        }
        for s in self.screens.iter_mut().filter(|s| s.wants_frame()) {
            let Some((surface, _)) = &s.target else { continue };
            let Egl { api, display, context, .. } = &self.egl;
            api.make_current(*display, Some(*surface), Some(*surface), Some(*context))?;
            let [w, h] = s.pixels();
            self.gfx.begin(w as i32, h as i32);
            self.gfx.draw(View::cover(self.scene.size, w, h), w, h, &self.tex, &quads, Some((&self.scene, &audio)));
            if s.icons && !self.icon_tex.is_empty() {
                let icons = icon_quads(self.icon_tex.len(), self.hover_icon, s.size[1]);
                self.gfx.draw(View { scale: s.scale as f32, x: 0., y: 0. }, w, h, &self.icon_tex, &icons, None);
            }
            let wl = s.layer.wl_surface();
            wl.frame(&self.qh, FrameCallbackData(wl.clone()));
            (s.ready, s.drawn) = (false, true);
            api.swap_buffers(*display, *surface)?;
        }
        Ok(())
    }

    fn icon_at(&self, s: &Screen, x: f32, y: f32) -> Option<usize> {
        let hit = |i: &usize| {
            let [ix, iy, w, h] = icons::place(*i, s.size[1]);
            x >= ix && x < ix + w && y >= iy && y < iy + h
        };
        (0..self.icons.len()).find(hit).filter(|_| s.icons)
    }

    fn click(&mut self, icon: Option<usize>, p: [f32; 2]) {
        let Some(i) = icon else {
            self.awake = Instant::now() + AWAKE;
            self.windows_changed();
            let args = match self.scene.click(p) {
                Some(Action::PauseMusic) => "play-pause",
                Some(Action::NextTrack) => "next",
                None => return,
            };
            return crate::spawn(Command::new("playerctl").arg(args));
        };
        match self.last_click.take() {
            Some((last, at)) if last == i && at.elapsed() < DOUBLE_CLICK => icons::open(&self.icons[i].path),
            _ => self.last_click = Some((i, Instant::now())),
        }
    }
}

fn icon_quads(n: usize, hover: Option<usize>, height: f32) -> Vec<Quad> {
    let quad = |i: usize, tex, color, grow: f32| {
        let [x, y, w, h] = icons::place(i, height);
        let center = [x + w / 2., y + h / 2.];
        Quad { tex, layer: 0, center, half: [w / 2. * grow, h / 2. * grow], rot: 0., mirror: false, color, add: false }
    };
    let glow = hover.map(|i| Quad { add: true, ..quad(i, Paint::Light, [0.8, 0.7, 1., 0.6], 1.2) });
    glow.into_iter().chain((0..n).map(|i| quad(i, Paint::Image(i), [1.; 4], 1.))).collect()
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, factor: i32) {
        let Some(i) = self.screens.iter().position(|s| s.layer.wl_surface() == surface) else { return };
        self.screens[i].scale = factor;
        surface.set_buffer_scale(factor);
        if self.screens[i].target.is_some() && self.resize(i).is_err() {
            self.failed = true;
        }
    }

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        if let Some(s) = self.screens.iter_mut().find(|s| s.layer.wl_surface() == surface) {
            s.ready = true;
            self.schedule();
        }
    }

    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.open(output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let origin = self.outputs.info(&output).and_then(|i| i.logical_position) == Some((0, 0));
        if let Some(i) = self.screens.iter().position(|s| s.output == output) {
            self.screens[i].icons = origin;
            self.set_input_region(i);
        }
        self.windows_changed();
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if let Some(i) = self.screens.iter().position(|s| s.output == output) {
            self.close(i);
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(i) = self.screens.iter().position(|s| &s.layer == layer) {
            self.close(i);
        }
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        let Some(i) = self.screens.iter().position(|s| &s.layer == layer) else { return };
        let size = [c.new_size.0.max(1) as f32, c.new_size.1.max(1) as f32];
        self.screens[i].size = size;
        if let Err(e) = self.resize(i) {
            eprintln!("vitral: {e}");
            self.failed = true;
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer && self.pointer.is_none() {
            if let Ok(p) = self.seats.get_pointer(qh, &seat) {
                let shape = self.cursors.as_ref().map(|c| c.get_shape_device(&p, qh));
                self.pointer = Some((p, shape));
            }
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer {
            if let Some((p, shape)) = self.pointer.take() {
                shape.inspect(|s| s.destroy());
                p.release();
            }
        }
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for e in events {
            let Some(s) = self.screens.iter().find(|s| s.layer.wl_surface() == &e.surface) else { continue };
            let (x, y) = (e.position.0 as f32, e.position.1 as f32);
            let p = View::cover(self.scene.size, s.size[0], s.size[1]).to_scene(x, y);
            let icon = self.icon_at(s, x, y);
            match e.kind {
                PointerEventKind::Leave { .. } => {
                    self.hover_icon = None;
                    self.scene.pointer(None);
                    continue;
                }
                PointerEventKind::Enter { serial } => {
                    if let Some((_, Some(shape))) = &self.pointer {
                        shape.set_shape(serial, Shape::Pointer);
                    }
                }
                PointerEventKind::Press { button: LEFT, .. } => self.click(icon, p),
                _ => {}
            }
            self.hover_icon = icon;
            self.scene.pointer(icon.is_none().then_some(p));
        }
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_registry!(App);
delegate_dispatch2!(App);
