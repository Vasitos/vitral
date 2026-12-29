//! Draws the scene's `Quad`s with OpenGL ES 3. Everything uses premultiplied alpha.
use crate::{
    asset::{Asset, Pixels},
    audio::Snapshot,
    effect::{self, Effect},
    scene::{Folder, Paint, Quad, Scene, Source},
};
use glow::HasContext;
use std::{collections::HashMap, path::Path, sync::Arc};

const BC3: u32 = 0x83F3; // COMPRESSED_RGBA_S3TC_DXT5_EXT

const VERT: &str = r#"uniform vec4 u_view; // scale xy, offset xy
uniform vec4 u_rect; // center xy, half xy
uniform float u_rot;
uniform float u_mirror;
out vec2 uv;
void main() {
    vec2 c = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    uv = vec2(mix(c.x, 1.0 - c.x, u_mirror), c.y);
    vec2 p = (c * 2.0 - 1.0) * u_rect.zw;
    float s = sin(u_rot), k = cos(u_rot);
    p = vec2(p.x * k - p.y * s, p.x * s + p.y * k) + u_rect.xy;
    gl_Position = vec4(p * u_view.xy + u_view.zw, 0.0, 1.0);
}"#;

const FRAG: &str = r#"precision highp float;
precision highp sampler2DArray;
uniform sampler2DArray u_tex;
uniform float u_layer; // -1: light without a texture; -2 to -5: video
uniform vec4 u_color;
uniform float u_add;
in vec2 uv;
out vec4 color;
void main() {
    if (u_layer < -1.5) {
        // Its colors fill only the first quarter of their layers.
        vec2 at = min(uv * 0.5, 0.5 - 0.5 / vec2(textureSize(u_tex, 0).xy));
        vec3 c = vec3(texture(u_tex, vec3(uv, 0.0)).r, texture(u_tex, vec3(at, 1.0)).r, texture(u_tex, vec3(at, 2.0)).r);
        c -= vec3(16.0, 128.0, 128.0) / 255.0;
        c = u_layer < -3.5 ? c + vec3(16.0 / 255.0, 0.0, 0.0) : c * vec3(255.0 / 219.0, vec2(255.0 / 224.0));
        bool small = mod(-u_layer, 2.0) > 0.5;
        vec4 k = small ? vec4(1.402, 0.34414, 0.71414, 1.772) : vec4(1.5748, 0.18732, 0.46812, 1.8556);
        color = vec4(clamp(vec3(c.x + k.x * c.z, c.x - k.y * c.y - k.z * c.z, c.x + k.w * c.y), 0.0, 1.0), 1.0);
    } else if (u_layer < 0.0) {
        float d = clamp(1.0 - length(uv * 2.0 - 1.0), 0.0, 1.0);
        color = vec4(d * d);
    } else {
        color = texture(u_tex, vec3(uv, u_layer));
    }
    color *= vec4(u_color.rgb * u_color.a, u_color.a);
    color.a *= 1.0 - u_add; // without alpha, premultiplied blending adds
}"#;

/// From wallpaper to screen: scale and offset in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}

impl View {
    /// Fills the screen without distortion; crops what is left over.
    pub fn cover(size: [f32; 2], w: f32, h: f32) -> Self {
        let scale = (w / size[0]).max(h / size[1]);
        View { scale, x: (w - size[0] * scale) / 2., y: (h - size[1] * scale) / 2. }
    }

    pub fn to_scene(self, x: f32, y: f32) -> [f32; 2] {
        [(x - self.x) / self.scale, (y - self.y) / self.scale]
    }

    pub fn to_screen(self, r: [f32; 4]) -> [f32; 4] {
        [r[0] * self.scale + self.x, r[1] * self.scale + self.y, r[2] * self.scale, r[3] * self.scale]
    }
}

/// A graphics card program with the inputs it always takes.
struct Program {
    id: glow::Program,
    /// u_view, u_rect, u_rot, u_mirror, u_layer, u_color, u_add
    loc: [Option<glow::UniformLocation>; 7],
    /// What the engine gives every effect, in the order of `GIVEN`, and the effect's own controls. Asked only once: by
    /// name, on every frame, the driver has to look for them.
    given: [Option<glow::UniformLocation>; GIVEN.len()],
    pictures: [Option<glow::UniformLocation>; 2],
    own: HashMap<String, glow::UniformLocation>,
}

const GIVEN: [&str; 12] = ["time", "size", "since", "bands", "bass", "mids", "treble", "volume", "beat", "mouse", "touch", "hour"];

impl Program {
    /// `effect` is the code of the person, inside `frag`.
    fn new(gl: &glow::Context, vert: &str, frag: &str, effect: &str) -> Result<Self, String> {
        unsafe {
            let id = gl.create_program()?;
            let mut error = String::new();
            for (kind, src) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    error = gl.get_shader_info_log(s);
                }
                gl.attach_shader(id, s);
                // Deleted together with the program.
                gl.delete_shader(s);
            }
            if error.is_empty() {
                gl.link_program(id);
                if gl.get_program_link_status(id) {
                    let loc = ["u_view", "u_rect", "u_rot", "u_mirror", "u_layer", "u_color", "u_add"].map(|n| gl.get_uniform_location(id, n));
                    let given = GIVEN.map(|n| gl.get_uniform_location(id, effect::uniform(effect, n)));
                    let own = effect::params(effect).unwrap_or_default().into_iter();
                    let own = own.filter_map(|p| Some((gl.get_uniform_location(id, &p.name)?, p.name))).map(|(at, name)| (name, at)).collect();
                    let pictures = ["u_picture", "u_mask"].map(|n| gl.get_uniform_location(id, n));
                    return Ok(Program { id, loc, given, pictures, own });
                }
                error = gl.get_program_info_log(id);
            }
            gl.delete_program(id);
            Err(error.trim().to_string())
        }
    }
}

/// A picture off screen, to enlarge it or to put it on several monitors.
struct Canvas {
    frame: glow::Framebuffer,
    image: glow::Renderbuffer,
    /// The version of the wallpaper it has, if it will be asked for again.
    holds: Option<u64>,
}

pub struct Gfx {
    gl: Arc<glow::Context>,
    vao: glow::VertexArray,
    main: Program,
    /// One program per distinct source, so moving a control does not compile again.
    effects: HashMap<String, Program>,
    version: &'static str,
    s3tc: bool,
    /// Where it is drawn before the screen, one per size.
    canvases: HashMap<[i32; 2], Canvas>,
}

/// Files that go to the card as soon as they are read.
struct Straight<'a> {
    folder: Folder<'a>,
    gfx: &'a Gfx,
    tex: Vec<glow::Texture>,
}

impl Source for Straight<'_> {
    fn asset(&mut self, name: &str) -> Result<Asset, String> {
        let mut a = self.folder.asset(name)?;
        self.tex.push(self.gfx.upload(&a, false)?);
        a.drop_data();
        Ok(a)
    }

    fn code(&mut self, name: &str) -> Result<String, String> {
        self.folder.code(name)
    }
}

impl Gfx {
    pub fn new(gl: Arc<glow::Context>) -> Result<Self, String> {
        // The engine uses OpenGL ES; the panel window may bring the desktop one.
        let version = if gl.version().is_embedded { "300 es" } else { "330 core" };
        let head = format!("#version {version}\n");
        let main = Program::new(&gl, &(head.clone() + VERT), &(head + FRAG), "")?;
        let vao = unsafe { gl.create_vertex_array()? };
        let s3tc = gl.supported_extensions().contains("GL_EXT_texture_compression_s3tc");
        Ok(Gfx { gl, vao, main, effects: HashMap::new(), version, s3tc, canvases: HashMap::new() })
    }

    /// Compiles missing effects and drops unused ones. One that fails is not drawn; the others are.
    pub fn prepare(&mut self, effects: &[Effect]) -> Result<(), String> {
        let result = self.compile(effects);
        self.keep_effects(|source| effects.iter().any(|e| e.source == source));
        result
    }

    fn compile(&mut self, effects: &[Effect]) -> Result<(), String> {
        let mut result = Ok(());
        for e in effects {
            if !self.effects.contains_key(&e.source) {
                let vert = format!("#version {}\n{VERT}", self.version);
                let program = Program::new(&self.gl, &vert, &effect::shader(&e.source, self.version), &e.source).map_err(|m| format!("{}:\n{m}", e.name));
                match program {
                    Ok(p) => drop(self.effects.insert(e.source.clone(), p)),
                    Err(e) => result = Err(e),
                }
            }
        }
        result
    }

    pub fn keep_effects(&mut self, used: impl Fn(&str) -> bool) {
        let gl = &self.gl;
        self.effects.retain(|source, p| {
            let used = used(source);
            if !used {
                unsafe { gl.delete_program(p.id) };
            }
            used
        });
    }

    /// Reads a wallpaper, sending each image to the card before reading the next one: some have 150 MB of them.
    pub fn open(&mut self, dir: &Path) -> Result<(Scene, Vec<glow::Texture>), String> {
        let mut source = Straight { folder: Folder(dir), gfx: self, tex: Vec::new() };
        let scene = Scene::load_from(dir, &mut source);
        let tex = source.tex;
        match scene {
            Ok(mut scene) => self.load(&mut scene, tex).map(|tex| (scene, tex)),
            Err(e) => {
                tex.into_iter().for_each(|t| self.delete(t));
                Err(e)
            }
        }
    }

    /// Uploads the images that are not in `all` yet.
    fn load(&mut self, scene: &mut Scene, mut all: Vec<glow::Texture>) -> Result<Vec<glow::Texture>, String> {
        let mut result = self.compile(&scene.effects);
        all.iter().filter(|_| scene.sharp).for_each(|t| self.enlarge(*t, true));
        for a in scene.assets.iter_mut().skip(all.len()) {
            result = result.and_then(|_| self.upload(a, scene.sharp)).map(|t| all.push(t));
            a.drop_data();
        }
        if let Err(e) = result {
            all.into_iter().for_each(|t| self.delete(t));
            return Err(e);
        }
        Ok(all)
    }

    /// `sharp`: when enlarged, pixels stay visible instead of being smoothed.
    fn enlarge(&self, tex: glow::Texture, sharp: bool) {
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(tex));
            self.gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_MAG_FILTER, if sharp { glow::NEAREST } else { glow::LINEAR } as i32);
        }
    }

    /// Uploads again what changed, like the time or a video.
    pub fn refresh(&self, scene: &mut Scene, tex: &mut [glow::Texture]) -> Result<(), String> {
        for i in std::mem::take(&mut scene.changed) {
            if scene.assets[i].video.is_some() {
                self.fill(tex[i], &scene.assets[i]);
            } else {
                let new = self.upload(&scene.assets[i], scene.sharp)?;
                self.delete(std::mem::replace(&mut tex[i], new));
            }
            scene.assets[i].drop_data();
        }
        Ok(())
    }

    /// Puts a frame of a video over the previous one.
    fn fill(&self, tex: glow::Texture, a: &Asset) {
        let (w, h) = (a.crop[2] as usize, a.crop[3] as usize);
        let Some((light, colors)) = a.data.split_at_checked(w * h) else { return };
        let gl = &self.gl;
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(tex));
            // Rows of any length, not only multiples of four.
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            let planes = [(light, w, h)].into_iter().chain(colors.chunks_exact(w * h / 4).map(|c| (c, w / 2, h / 2)));
            for (z, (px, w, h)) in planes.enumerate() {
                let px = glow::PixelUnpackData::Slice(Some(px));
                gl.tex_sub_image_3d(glow::TEXTURE_2D_ARRAY, 0, 0, 0, z as i32, w as i32, h as i32, 1, glow::RED, glow::UNSIGNED_BYTE, px);
            }
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        }
    }

    pub fn upload(&self, a: &Asset, sharp: bool) -> Result<glow::Texture, String> {
        let gl = &self.gl;
        let (w, h, n) = (a.crop[2] as i32, a.crop[3] as i32, a.layers as i32);
        unsafe {
            let limit = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE).min(16384);
            if w > limit || h > limit {
                return Err(tr!("{0}x{1} image, the maximum is {2}", w, h, limit));
            }
            let tex = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(tex));
            let layer_len = a.data.len() / n as usize;
            let bc3 = a.pixels == Pixels::Bc3;
            let native = bc3 && self.s3tc;
            let video = matches!(a.pixels, Pixels::Yuv { .. });
            gl.tex_storage_3d(glow::TEXTURE_2D_ARRAY, 1, if native { BC3 } else if video { glow::R8 } else { glow::RGBA8 }, w, h, n);
            if video {
                self.fill(tex, a);
            }
            for (z, px) in a.data.chunks_exact(layer_len.max(1)).enumerate().filter(|_| !video) {
                if native {
                    let px = glow::CompressedPixelUnpackData::Slice(px);
                    gl.compressed_tex_sub_image_3d(glow::TEXTURE_2D_ARRAY, 0, 0, 0, z as i32, w, h, 1, BC3, px);
                    continue;
                }
                let mut plain = Vec::new();
                if bc3 {
                    plain.resize((w * h * 4) as usize, 0);
                    texpresso::Format::Bc3.decompress(px, w as usize, h as usize, &mut plain);
                }
                let px = glow::PixelUnpackData::Slice(Some(if bc3 { &plain } else { px }));
                gl.tex_sub_image_3d(glow::TEXTURE_2D_ARRAY, 0, 0, 0, z as i32, w, h, 1, glow::RGBA, glow::UNSIGNED_BYTE, px);
            }
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, k, v as i32);
            }
            self.enlarge(tex, sharp);
            match gl.get_error() {
                glow::NO_ERROR => Ok(tex),
                e => Err(format!("the graphics card rejected an image (error {e:#x})")),
            }
        }
    }

    pub fn delete(&self, tex: glow::Texture) {
        unsafe { self.gl.delete_texture(tex) }
    }

    pub fn begin(&self, w: i32, h: i32) {
        unsafe {
            self.gl.viewport(0, 0, w, h);
            self.gl.clear_color(0., 0., 0., 1.);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    /// Clears the screen and paints on it. With `detail` below 100 it paints fewer pixels and enlarges them: effects cost as
    /// much as the pixels they fill. With `shared`, the version of what it paints, the next monitor of this size gets a copy.
    pub fn frame(&mut self, [w, h]: [f32; 2], detail: u32, shared: Option<u64>, paint: impl FnOnce(&Self)) -> Result<(), String> {
        let full = [w as i32, h as i32];
        let size = full.map(|v| (v * detail as i32 / 100).max(1));
        if size == full && shared.is_none() {
            self.begin(full[0], full[1]);
            paint(self);
            return Ok(());
        }
        unsafe {
            if !self.canvases.contains_key(&size) {
                // Monitors and settings change: the sizes nobody uses are not kept forever.
                if self.canvases.len() >= 4 {
                    self.canvases.drain().for_each(|(_, c)| {
                        self.gl.delete_framebuffer(c.frame);
                        self.gl.delete_renderbuffer(c.image);
                    });
                }
                let image = self.gl.create_renderbuffer()?;
                self.gl.bind_renderbuffer(glow::RENDERBUFFER, Some(image));
                self.gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, size[0], size[1]);
                let frame = self.gl.create_framebuffer()?;
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
                self.gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(image));
                self.canvases.insert(size, Canvas { frame, image, holds: None });
            }
            let Canvas { frame, holds, .. } = self.canvases[&size];
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            if shared.is_none() || holds != shared {
                self.begin(size[0], size[1]);
                paint(self);
                self.canvases.entry(size).and_modify(|c| c.holds = shared);
            }
            self.gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
            self.gl.blit_framebuffer(0, 0, size[0], size[1], 0, 0, full[0], full[1], glow::COLOR_BUFFER_BIT, glow::LINEAR);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.viewport(0, 0, full[0], full[1]);
        }
        Ok(())
    }

    /// `scene` is where the effects come from; without it there are only images and lights.
    pub fn draw(&self, v: View, w: f32, h: f32, tex: &[glow::Texture], quads: &[Quad], scene: Option<(&Scene, &Snapshot)>) {
        let gl = &self.gl;
        let view = [2. * v.scale / w, -2. * v.scale / h, 2. * v.x / w - 1., 1. - 2. * v.y / h];
        let mut current = None;
        unsafe {
            // The editor draws inside egui's window, which leaves everything its own way.
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            for q in quads.iter().filter(|q| q.color[3] > 0.) {
                let mut layer = -1.;
                let mut program = &self.main;
                let mut effect = None;
                match q.tex {
                    Paint::Light => {}
                    Paint::Image(t) => {
                        layer = match scene.and_then(|(s, _)| s.assets.get(t)).map(|a| a.pixels) {
                            Some(Pixels::Yuv { full, small }) => -2. - small as u8 as f32 - 2. * full as u8 as f32,
                            _ => q.layer as f32,
                        };
                        gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(tex[t]));
                    }
                    Paint::Effect(i) => {
                        let Some((scene, audio)) = scene else { continue };
                        let e = &scene.effects[i];
                        let Some(p) = self.effects.get(&e.source) else { continue };
                        (program, effect) = (p, Some((e, scene, audio)));
                    }
                }
                if current != Some(program.id) {
                    gl.use_program(Some(program.id));
                    gl.uniform_4_f32_slice(program.loc[0].as_ref(), &view);
                    current = Some(program.id);
                }
                if let Some((e, scene, audio)) = effect {
                    let set = |at: Option<&glow::UniformLocation>, v: &[f32]| match v {
                        [x] => gl.uniform_1_f32(at, *x),
                        [x, y] => gl.uniform_2_f32(at, *x, *y),
                        [x, y, z] => gl.uniform_3_f32(at, *x, *y, *z),
                        _ => gl.uniform_1_f32_slice(at, v),
                    };
                    // From the wallpaper to this canvas.
                    let on = |p: [f32; 2]| [0, 1].map(|i| (p[i] - q.center[i]) / (q.half[i] * 2.) + 0.5);
                    let given: [&[f32]; GIVEN.len()] = [
                        &[scene.time], &[q.half[0] * 2., q.half[1] * 2.], &[e.since], &audio.bars, &[audio.bass], &[audio.mid], &[audio.treble],
                        &[audio.level], &[audio.hit()], &on(scene.mouse), &on(e.touch), &[scene.hour],
                    ];
                    program.given.iter().zip(given).for_each(|(at, v)| set(at.as_ref(), v));
                    e.values.iter().for_each(|(name, v)| set(program.own.get(name), v));
                    for (unit, at) in program.pictures.iter().enumerate().filter(|(_, at)| at.is_some()) {
                        gl.active_texture(glow::TEXTURE0 + unit as u32);
                        gl.bind_texture(glow::TEXTURE_2D_ARRAY, e.pictures[unit].map(|i| tex[i]));
                        gl.uniform_1_i32(at.as_ref(), unit as i32);
                        gl.active_texture(glow::TEXTURE0);
                    }
                }
                let [_, rect, rot, mirror, at, color, add] = &program.loc;
                gl.uniform_4_f32(rect.as_ref(), q.center[0], q.center[1], q.half[0], q.half[1]);
                gl.uniform_1_f32(rot.as_ref(), q.rot);
                gl.uniform_1_f32(mirror.as_ref(), q.mirror as i32 as f32);
                gl.uniform_1_f32(at.as_ref(), layer);
                gl.uniform_4_f32_slice(color.as_ref(), &q.color);
                gl.uniform_1_f32(add.as_ref(), q.add as i32 as f32);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
        }
    }

    /// `vitral snapshot`: returns the last instant, or with `all` the earlier ones too, 15 per second.
    pub fn snapshot(
        &mut self, mut scene: Scene, audio: impl Fn(f64) -> Snapshot, secs: f32, click: Option<([f32; 2], f32)>, all: bool,
        mut save: impl FnMut(i32, i32, Vec<u8>) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut tex = self.load(&mut scene, Vec::new())?;
        scene.patient = true;
        let [w, h] = scene.size;
        let step = 1. / 30.;
        let steps = (secs / step) as usize;
        let mut next = 0.;
        for i in 0..=steps {
            if let Some((p, every)) = click.filter(|_| i as f32 * step >= next) {
                scene.click(p);
                next += every;
            }
            let audio = audio(i as f64 * step as f64 * 2.);
            scene.update(step, &audio);
            if i == steps || (all && i % 2 == 0) {
                let mut quads = Vec::new();
                self.refresh(&mut scene, &mut tex)?;
                scene.draw(&audio, &mut quads);
                let px = self.offscreen(w as i32, h as i32, || {
                    self.begin(w as i32, h as i32);
                    self.draw(View::cover(scene.size, w, h), w, h, &tex, &quads, Some((&scene, &audio)));
                })?;
                save(w as i32, h as i32, px)?;
            }
        }
        Ok(())
    }

    /// Draws off screen and returns the pixels (for `vitral snapshot`).
    pub fn offscreen(&self, w: i32, h: i32, paint: impl FnOnce()) -> Result<Vec<u8>, String> {
        let gl = &self.gl;
        unsafe {
            let rb = gl.create_renderbuffer()?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rb));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, w, h);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(gl.create_framebuffer()?));
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(rb));
            paint();
            let mut px = vec![0; (w * h * 4) as usize];
            gl.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
            // OpenGL returns the image bottom up.
            Ok(px.chunks_exact((w * 4) as usize).rev().flatten().copied().collect())
        }
    }
}
