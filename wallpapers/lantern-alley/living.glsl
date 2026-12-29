// Brings a still image to life. The mask tells its parts apart: red is how close each point is, green what the wind moves
// and blue the water. Green and blue together is falling water. Where it is half transparent is the sky.
// Nothing may move much more than its neighbor, or straight lines come out in zigzag: every push is wide and smooth.
uniform float depth;  // 0..2 = 1 Depth
uniform float wind;   // 0..2 = 1 Wind
uniform float clouds; // 0..2 = 1 Clouds
uniform float water;  // 0..2 = 1 Water
uniform float lights; // 0..2 = 1 Lights with the music
uniform float rays;   // 0..1 = 0 Rays of light
uniform float sun_x;  // 0..1 = 0.5 Where the light is, across
uniform float sun_y;  // 0..1 = 0.3 Where the light is, down

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    vec2 j = floor(i + 1.5);
    return mix(mix(hash(i), hash(vec2(j.x, i.y)), f.x), mix(hash(vec2(i.x, j.y)), hash(j), f.x), f.y);
}

// Close, wind, water and sky.
vec4 parts(vec2 p) {
    vec4 m = mask(p);
    return vec4(m.rgb / max(m.a, 0.1), clamp((1.0 - m.a) * 2.0, 0.0, 1.0));
}

// Moves the image forever along `way`: two copies half a turn apart, and each one is faint when it jumps back.
vec3 flow(vec2 p, vec2 way, float turn, vec3 still, bool sky) {
    float a = fract(turn), b = fract(turn + 0.5);
    vec2 pa = p - way * (a - 0.5), pb = p - way * (b - 0.5);
    vec4 ma = parts(pa), mb = parts(pb);
    // What comes from another part of the image does not count.
    vec3 ca = mix(still, picture(pa).rgb, sky ? ma.w : min(ma.g, ma.b));
    vec3 cb = mix(still, picture(pb).rgb, sky ? mb.w : min(mb.g, mb.b));
    return mix(ca, cb, smoothstep(0.0, 1.0, abs(a * 2.0 - 1.0)));
}

vec4 effect(vec2 uv) {
    // The mouse moves the camera, and by itself it breathes. What is close moves more.
    vec2 look = (mouse - 0.5) * vec2(0.026, 0.015) + vec2(sin(time * 0.23), sin(time * 0.17)) * vec2(0.005, 0.003);
    vec2 p = (uv - 0.5) * (1.0 - 0.030 * depth) + 0.5;
    p += look * depth * (parts(p).r - 0.4);
    vec4 m = parts(p);
    float falls = min(m.g, m.b), leaves = m.g - falls, still = m.b - falls, near = m.r;

    // Gusts cross the image from left to right.
    float gust = noise(p * vec2(3.0, 1.6) - vec2(time * 0.42, time * 0.05));
    float small = noise(p * vec2(9.0, 6.0) - vec2(time * 0.90, -time * 0.12) + 30.0);
    p += vec2((gust - 0.5) * 0.0105 + (small - 0.5) * 0.0034, (small - 0.5) * 0.0026) * leaves * wind;

    // Swell: long waves lying down, always as tall: if that changed from point to point they would pile up in rings.
    float swell = sin(p.y * 58.0 + time * 1.1 + 2.0 * noise(p * vec2(5.0, 3.0) + time * 0.10));
    float cross = sin(p.y * 33.0 - time * 0.8 + p.x * 9.0 + 3.0 * noise(p * vec2(4.0, 6.0) - time * 0.08));
    p += vec2(swell + cross, cross * 0.6) * mix(0.0004, 0.0013, near) * still * water;

    vec3 c = picture(p).rgb;
    if (m.w * clouds > 0.0) {
        c = mix(c, flow(p, vec2(0.009, 0.0) * clouds, time * 0.030, c, true), m.w);
    }
    if (falls * water > 0.0) {
        vec3 down = flow(p, vec2(0.0, 0.040), time * 0.75, c, false);
        float foam = noise(vec2(p.x * 170.0, p.y * 9.0 - time * 3.2)) * 0.6 + noise(vec2(p.x * 60.0, p.y * 4.0 - time * 2.0)) * 0.4;
        c = mix(c, down * (0.88 + 0.30 * foam), falls * min(water, 1.0));
    }
    float bright = dot(c, vec3(0.3, 0.55, 0.15));
    c *= 1.0 + leaves * (1.0 - m.w) * wind * (gust - 0.5) * 0.36;
    // The light that is already on the water comes and goes with the waves.
    c *= 1.0 + still * water * (swell + cross) * 0.045 * smoothstep(0.10, 0.60, bright);

    // Lamps and signs flicker a little, and light up with the bass.
    // Not next to the sky, whose light would draw an outline around everything in front of it.
    vec2 e = vec2(0.006, 0.0), f = vec2(0.0, 0.010);
    float open = max(m.w, max(max(parts(p + e).w, parts(p - e).w), max(parts(p + f).w, parts(p - f).w)));
    float hot = smoothstep(0.55, 0.95, max(c.r, max(c.g, c.b))) * (1.0 - open) * (1.0 - 0.7 * m.b) * smoothstep(0.14, 0.26, m.r);
    float flicker = noise(uv * vec2(5.0, 3.0) + vec2(time * 1.3, -time * 1.0)) - 0.5;
    c += c * (1.0 - 0.6 * c) * hot * lights * (flicker * 0.16 + bass * 0.35);

    if (rays > 0.0) {
        vec2 sun = vec2(sun_x, sun_y), away = (uv - sun) * vec2(size.x / size.y, 1.0);
        float far = length(away);
        // By direction and not by angle, which jumps from one turn to the next.
        vec2 to = away / max(far, 0.001);
        float beam = noise(to * 5.0 + time * 0.10 + 20.0) * noise(to * 12.0 - time * 0.13 + 40.0);
        c += picture(sun).rgb * rays * (beam * 1.3 + 0.12) * exp(-far * 1.9) * (0.8 + 0.6 * bass);
    }
    return vec4(c, 1.0);
}
