// Draws Vitral wallpapers in a canvas, with the same code the program uses (src/effect.rs and src/gfx.rs).
const SIZE = [1920, 1080];
const GIVEN = ['time', 'size', 'since', 'bands', 'bass', 'mids', 'treble', 'volume', 'beat', 'mouse', 'touch', 'hour'];

const VERT = `#version 300 es
uniform vec4 u_view; uniform vec4 u_rect; out vec2 uv;
void main() {
  vec2 c = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  uv = c;
  gl_Position = vec4((c * u_rect.zw + u_rect.xy) * u_view.xy + u_view.zw, 0.0, 1.0);
}`;
const HEAD = `#version 300 es
precision highp float;
uniform float time; uniform vec2 size; uniform float bass, mids, treble, volume, beat; uniform float bands[16]; uniform float since;
uniform vec4 u_color; uniform float u_add;
uniform vec2 mouse; uniform vec2 touch; uniform float hour;
in vec2 uv; out vec4 u_out;
#line 1
`;
// The image of a layer and its mask, for the code that asks for them.
const pictures = (source) => ['picture', 'mask'].filter((n) => source.includes(`${n}(`))
  .map((n) => `uniform sampler2D u_${n}; vec4 ${n}(vec2 uv) { return texture(u_${n}, uv); }\n`).join('');
const TAIL = `
void main() { vec4 c = clamp(effect(uv), 0.0, 1.0); c.a *= u_color.a; u_out = vec4(c.rgb * u_color.rgb * c.a, c.a * (1.0 - u_add)); }`;

/** The controls an effect declares, with their first value: `uniform float speed; // 0..3 = 1 Speed` */
export function params(source) {
  return [...source.matchAll(/^\s*uniform (float|vec3) (\w+);\s*\/\/[^=\n]*=\s*(.+)$/gm)].map(([, kind, name, rest]) => {
    const values = rest.trim().split(/\s+/).map(Number);
    return { name, value: values.slice(0, kind === 'vec3' ? 3 : 1) };
  });
}

export const SILENCE = { bands: new Float32Array(16), bass: 0, mids: 0, treble: 0, volume: 0, beat: 0 };

export class Live {
  /** `most`: pixels across, at most. `pace`: frames per second. */
  constructor(canvas, { most = 1440, pace = 30 } = {}) {
    this.canvas = canvas;
    this.gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'low-power' });
    if (!this.gl || this.gl.isContextLost()) throw new Error('WebGL 2 is missing');
    this.parallel = this.gl.getExtension('KHR_parallel_shader_compile');
    this.gl.bindVertexArray(this.gl.createVertexArray());
    Object.assign(this, { most, pace, scale: 1, scene: null, textures: new Map(), time: 24, mouse: [0.5, 0.5], hour: null, frames: 0, slow: 0, programs: new Map(), last: 0, wants: 0 });
    canvas.addEventListener('webglcontextlost', () => { this.lost = true; this.onlost?.(); });
  }

  async compile(source) {
    if (this.programs.has(source)) return this.programs.get(source);
    const gl = this.gl;
    const id = gl.createProgram();
    const shaders = [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, HEAD.replace('#line 1', () => `${pictures(source)}#line 1`) + source + TAIL]].map(([kind, code]) => {
      const s = gl.createShader(kind);
      gl.shaderSource(s, code);
      gl.compileShader(s);
      gl.attachShader(id, s);
      return s;
    });
    gl.linkProgram(id);
    // The page keeps moving while the driver works.
    while (this.parallel && !this.lost && !gl.getProgramParameter(id, this.parallel.COMPLETION_STATUS_KHR)) await new Promise((r) => setTimeout(r, 30));
    if (!gl.getProgramParameter(id, gl.LINK_STATUS)) {
      const message = gl.getShaderInfoLog(shaders[1]) || gl.getProgramInfoLog(id) || 'The effect does not compile';
      gl.deleteProgram(id);
      throw new Error(message.trim());
    }
    const at = (name) => gl.getUniformLocation(id, name);
    const program = { id, given: Object.fromEntries(GIVEN.map((n) => [n, at(n)])), view: at('u_view'), rect: at('u_rect'), color: at('u_color'), add: at('u_add') };
    program.own = params(source).map((p) => ({ ...p, at: at(p.name) }));
    gl.useProgram(id);
    ['u_picture', 'u_mask'].forEach((n, unit) => gl.uniform1i(at(n), unit));
    this.programs.set(source, program);
    return program;
  }

  async texture(file) {
    if (this.textures.has(file)) return this.textures.get(file);
    const { gl } = this;
    const image = await fetch(file).then((r) => (r.ok ? r.blob() : Promise.reject(new Error(`${file}: ${r.status}`))))
      .then((b) => createImageBitmap(b, { premultiplyAlpha: 'premultiply', colorSpaceConversion: 'none' }));
    const id = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, id);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, image);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    image.close();
    this.textures.set(file, id);
    return id;
  }

  /** Puts a wallpaper on once it is ready; until then the previous one stays. Tells whether it is the one on screen. */
  async show(wallpaper) {
    const turn = ++this.wants;
    const layers = await Promise.all(wallpaper.layers.map(async (l) => {
      const source = l.source ?? (l.source = await fetch(l.file).then((r) => (r.ok ? r.text() : Promise.reject(new Error(`${l.file}: ${r.status}`)))));
      const [program, ...pictures] = await Promise.all([this.compile(source), ...(l.pictures ?? []).map((f) => this.texture(f))]);
      return { ...l, program, textures: pictures };
    }));
    if (turn !== this.wants) return false;
    this.scene = { wallpaper, layers, events: {} };
    this.draw();
    // Only the images of the one on screen stay in the card.
    const used = new Set(layers.flatMap((l) => l.textures));
    for (const [file, id] of this.textures) if (!used.has(id)) { this.gl.deleteTexture(id); this.textures.delete(file); }
    return true;
  }

  /** From the page to the wallpaper, both from 0 to 1. */
  place(clientX, clientY) {
    const r = this.canvas.getBoundingClientRect();
    const k = Math.max(r.width / SIZE[0], r.height / SIZE[1]);
    return [0.5 + (clientX - r.left - r.width / 2) / (SIZE[0] * k), 0.5 + (clientY - r.top - r.height / 2) / (SIZE[1] * k)];
  }

  click(clientX, clientY) {
    if (!this.scene) return;
    const at = this.place(clientX, clientY);
    const event = this.scene.wallpaper.hits(...at);
    this.scene.events[event] = { time: this.time, at };
    this.draw();
  }

  resize() {
    const { clientWidth: w, clientHeight: h } = this.canvas;
    const k = Math.min(1, this.most / Math.max(w, 1)) * this.scale;
    const size = [Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k))];
    if (this.canvas.width !== size[0] || this.canvas.height !== size[1]) [this.canvas.width, this.canvas.height] = size;
  }

  draw(audio = this.audio?.() ?? SILENCE) {
    if (!this.scene || this.lost) return;
    this.resize();
    const { gl, canvas: { width: w, height: h } } = this;
    const k = Math.max(w / SIZE[0], h / SIZE[1]);
    const [x, y] = [(w - SIZE[0] * k) / 2, (h - SIZE[1] * k) / 2];
    const now = new Date();
    const hour = this.hour ?? now.getHours() + now.getMinutes() / 60;
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    for (const l of this.scene.layers) {
      const [left, top, wide, tall] = l.area;
      const event = this.scene.events[l.event];
      const on = ([a, b]) => [(a * SIZE[0] - left) / wide, (b * SIZE[1] - top) / tall];
      const { given: at, id, view, rect, color, add, own } = l.program;
      gl.useProgram(id);
      l.textures.forEach((t, unit) => { gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, t); });
      for (const { name, value, at } of own) {
        const v = l.settings?.[name] ?? value;
        value.length === 3 ? gl.uniform3fv(at, v) : gl.uniform1f(at, v);
      }
      gl.uniform4f(view, (2 * k) / w, (-2 * k) / h, (2 * x) / w - 1, 1 - (2 * y) / h);
      gl.uniform4f(rect, left, top, wide, tall);
      gl.uniform4f(color, 1, 1, 1, Math.min(1, l.base + l.gain * audio.volume));
      gl.uniform1f(add, l.add ? 1 : 0);
      gl.uniform1f(at.time, this.time);
      gl.uniform2f(at.size, ...(l.size ?? [wide, tall]));
      gl.uniform1f(at.since, event ? this.time - event.time : 3600);
      gl.uniform1fv(at.bands, audio.bands);
      for (const name of ['bass', 'mids', 'treble', 'volume', 'beat']) gl.uniform1f(at[name], audio[name]);
      gl.uniform2fv(at.mouse, on(this.mouse));
      gl.uniform2fv(at.touch, on(event?.at ?? [0.5, 0.5]));
      gl.uniform1f(at.hour, hour);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
    this.frames++;
  }

  start() {
    if (this.running) return;
    this.running = true;
    this.last = performance.now();
    const step = (now) => {
      if (!this.running) return;
      requestAnimationFrame(step);
      const gone = now - this.last;
      if (gone < 1000 / this.pace - 4) return;
      this.last = now;
      this.time += Math.min(gone, 100) / 1000;
      this.draw();
      this.measure(gone);
    };
    requestAnimationFrame(step);
  }

  stop() {
    this.running = false;
  }

  /** A slow card gets fewer pixels; one that still cannot keep up, as when there is none, stops on this frame. */
  measure(gone) {
    this.slow = gone > 1000 / this.pace + 22 && gone < 1500 ? this.slow + 1 : Math.max(0, this.slow - 0.5);
    if (this.slow < 12) return;
    this.slow = 0;
    if (this.scale > 0.4) return void (this.scale *= 0.7);
    this.tired = true;
    this.stop();
    this.ontired?.();
  }
}
