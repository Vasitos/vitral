// A car crosses the city on a wet night. Click it and it speeds up.
uniform vec3 paint;    // color = 0.80 0.10 0.22 Car
uniform vec3 neon;     // color = 1.0 0.22 0.62 Neon
uniform vec3 sky;      // color = 0.07 0.06 0.20 Sky
uniform float rain;    // 0..1 = 0.6 Rain

const float ROAD = 0.735; // where the wheels touch the ground

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(floor(i + vec2(1.5, 0.5))), f.x), mix(hash(floor(i + vec2(0.5, 1.5))), hash(floor(i + vec2(1.5, 1.5))), f.x), f.y);
}
float cover(float d) { return 1.0 - smoothstep(-0.0008, 0.0012, d); }
float box(vec2 p, vec2 h, float r) { vec2 d = abs(p) - h + r; return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r; }

float rush() { return since < 5.0 ? 0.5 - 0.5 * cos(since * 6.28318 / 5.0) : 0.0; }
// How far the car has gone: what a click adds is given back little by little, so nothing jumps.
float gone() { return time * 0.42 + 0.6 * rush(); }

// Its color, and whether there is one here.
vec4 buildings(vec2 p, float far, float go) {
    float x = p.x + go * (0.06 + 0.16 * far), w = 0.13 + 0.08 * far, id = floor(x / w), h = hash(vec2(id, far * 9.0));
    float f = fract(x / w), top = 0.50 - far * 0.02 - (0.10 + 0.30 * h) * (0.75 + 0.35 * far);
    float gap = 0.03 + 0.10 * hash(vec2(id, 3.0));
    if (p.y < top || f < gap * 0.4 || f > 1.0 - gap * 0.4) return vec4(0);
    vec3 wall = mix(sky * 1.9 + neon * 0.10, sky * 0.55, far);
    vec2 g = vec2(f * (6.0 + floor(h * 4.0)), (p.y - top) / (0.022 + 0.006 * far)), k = floor(g), q = fract(g);
    float on = step(0.62, hash(k + id * 7.0 + far)) * step(0.2, q.x) * step(q.x, 0.8) * step(0.25, q.y) * step(q.y, 0.8) * step(1.0, k.y);
    vec3 tone = mix(vec3(1.0, 0.75, 0.40), vec3(0.45, 0.80, 1.0), step(0.75, hash(k * 1.7 + id)));
    wall += tone * on * (0.28 + 0.35 * far) * (0.7 + 0.5 * bands[int(mod(k.x + id, 16.0))]);
    // Signs.
    if (h > 0.55) {
        vec2 s = vec2((f - 0.5) * w, p.y - top - 0.09 - 0.05 * h);
        float d = abs(box(s, vec2(0.018 + 0.02 * far, 0.045), 0.006)) - 0.0018;
        vec3 color = h > 0.8 ? neon : vec3(0.20, 0.85, 1.0);
        float glow = 0.75 + 0.35 * beat + 0.12 * sin(time * 9.0 + id) * step(0.9, h);
        wall += color * (cover(d) * 1.2 + 0.35 * exp(-max(d, 0.0) * 60.0)) * glow * (0.5 + 0.5 * far);
        wall += color * step(0.4, hash(floor(s * 160.0) + id)) * cover(box(s, vec2(0.010 + 0.012 * far, 0.036), 0.0)) * 0.6 * glow;
    }
    return vec4(wall, 1.0);
}

vec3 town(vec2 p, float go) {
    // From the closest: what it hides is not worked out.
    vec4 front = vec4(0);
    if (p.y > 0.05) for (int i = 2; i >= 0 && front.a == 0.0; i--) front = buildings(p, float(i) * 0.5, go);
    vec3 c = front.rgb;
    if (front.a == 0.0) {
        c = mix(sky * 0.5, sky * 1.5 + neon * 0.42, smoothstep(0.0, 0.62, p.y));
        c = mix(c, c * 1.5 + 0.02, 0.5 * noise(p * vec2(3.0, 7.0) + vec2(go * 0.03, 0.0)));
    }
    // Lamp posts, close.
    float x = p.x + go * 0.62, n = floor(x / 0.85), f = (fract(x / 0.85) - 0.5) * 0.85;
    float post = min(box(vec2(f, p.y - 0.50), vec2(0.0035, 0.24), 0.0), box(vec2(f - 0.045, p.y - 0.262), vec2(0.048, 0.0035), 0.0));
    c = mix(c, sky * 0.35, cover(post));
    vec2 b = vec2(f - 0.085, p.y - 0.27);
    c += vec3(1.0, 0.82, 0.55) * (0.9 * cover(box(b, vec2(0.018, 0.004), 0.003)) + 0.30 * exp(-length(b) * 13.0));
    c += vec3(1.0, 0.82, 0.55) * 0.07 * smoothstep(0.17, 0.0, abs(b.x) / max(b.y + 0.02, 0.01) * 0.35) * step(0.0, b.y);
    return c;
}

// The car, seen from the side, going right. Returns color and opacity; `q` in car lengths.
vec4 car(vec2 q, float go) {
    if (abs(q.x) > 0.56 || abs(q.y + 0.12) > 0.17) return vec4(0);
    q.y -= 0.0022 * sin(time * 9.0) * (1.0 + rush()) - 0.006 * rush() * q.x;
    float x = q.x;
    // The line of the roof, from the back to the front.
    float top = -0.135 - 0.018 * smoothstep(-0.5, -0.30, x) + 0.045 * smoothstep(0.12, 0.5, x);
    float cab = -0.150 - 0.112 * smoothstep(-0.36, -0.13, x) * (1.0 - smoothstep(0.02, 0.27, x));
    float low = -0.036 - 0.012 * smoothstep(0.38, 0.5, abs(x));
    float ends = abs(x) - 0.5 + 0.35 * pow(abs(q.y + 0.09), 1.6) * 3.0;
    float body = max(max(top - q.y, q.y - low), ends), hood = max(max(cab - q.y, q.y + 0.10), abs(x + 0.045) - 0.32);
    vec2 w = vec2(abs(x + 0.005) - 0.312, q.y + 0.050);
    float arch = length(w) - 0.066;
    float d = max(min(body, hood), -arch);
    float shade = smoothstep(-0.25, -0.04, q.y);
    vec3 c = paint * (0.95 - 0.70 * shade);
    // Reflections of the city sliding along the paint.
    float slide = noise(vec2(x * 5.0 + go * 2.2, q.y * 22.0));
    c += mix(neon, vec3(0.3, 0.8, 1.0), slide) * 0.40 * smoothstep(0.45, 0.8, slide) * (1.0 - shade);
    c += 0.55 * exp(-abs(q.y - top - 0.010) * 190.0) * step(hood, 0.02) * 0.6 + 0.35 * exp(-abs(q.y + 0.092) * 260.0);
    c *= 1.0 - 0.55 * cover(abs(q.y + 0.058) - 0.0012) - 0.5 * cover(max(abs(abs(x + 0.045) - 0.125) - 0.0012, max(top - q.y, q.y + 0.045)));
    float glass = max(max(cab + 0.016 - q.y, q.y + 0.150), max(abs(x + 0.045) - 0.265, -(abs(x + 0.035) - 0.006)));
    vec3 pane = mix(vec3(0.03, 0.04, 0.09), vec3(0.45, 0.55, 0.80), 0.30 * step(0.55, fract((x + q.y * 0.8) * 4.0 + go * 0.4)));
    pane = mix(pane, vec3(0.015), cover(length((q - vec2(0.055, -0.180)) * vec2(1.0, 0.85)) - 0.026));
    c = mix(c, pane, cover(glass));
    c = mix(c, vec3(1.0, 0.95, 0.80) * 1.2, cover(box(q - vec2(0.474, -0.092), vec2(0.018, 0.010), 0.007)));
    c = mix(c, vec3(1.0, 0.10, 0.12) * 1.15, cover(box(q - vec2(-0.483, -0.108), vec2(0.012, 0.012), 0.004)));
    float a = cover(d);
    c = mix(vec3(0.012), c, a);
    a = max(a, cover(max(arch - 0.001, max(q.y + 0.012, -q.y - 0.12))) * step(abs(w.x), 0.07));
    // Wheels.
    vec2 r = vec2(x + 0.005 - 0.312 * sign(x + 0.005), q.y + 0.055);
    float l = length(r), spin = atan(r.y, r.x) - go * 34.0;
    vec3 tire = vec3(0.025) + 0.05 * exp(-abs(l - 0.050) * 400.0);
    float spokes = smoothstep(0.2, 0.6, cos(spin * 5.0)) * step(l, 0.034) + cover(abs(l - 0.035) - 0.0025);
    tire = mix(tire, vec3(0.62, 0.65, 0.75), clamp(spokes, 0.0, 1.0) * (1.0 - 0.45 * rush()));
    c = mix(c, tire, cover(l - 0.0545));
    a = max(a, cover(l - 0.0545));
    return vec4(c, a);
}

vec4 effect(vec2 uv) {
    float ratio = size.x / size.y, go = gone(), fast = rush();
    vec2 p = vec2((uv.x - 0.5) * ratio, uv.y);
    vec2 at = vec2(-0.12 + 0.03 * sin(time * 0.21) + 0.26 * fast, ROAD);
    const float LONG = 0.62;
    vec3 c;
    if (p.y < 0.66) {
        c = town(p, go);
        // A low wall by the road.
        if (p.y > 0.605) c = mix(sky * 0.55, sky * 0.95, step(0.5, fract((p.x + go * 0.9) * 3.0)) * 0.35 + 0.4) + neon * 0.10 * exp(-(p.y - 0.605) * 160.0);
    } else {
        // The wet road is a mirror that ripples.
        float y = p.y - 0.66, depth = 1.0 + y * 3.2;
        vec2 r = vec2((p.x) / depth * 1.15 + go * 0.9, y * 24.0 / depth);
        float wet = noise(vec2(r.x * 7.0, r.y * 1.4)), grain = noise(vec2(p.x * 160.0 / depth + mod(go * 145.0, 997.0), p.y * 420.0));
        float shake = (noise(vec2(p.x * 24.0 + go * 9.0, p.y * 90.0 - time * 1.5)) - 0.5) * 0.045 * (0.4 + y * 4.0);
        vec3 mirror = town(vec2(p.x + shake, 0.60 - y * 1.55 + shake * 0.6), go);
        c = mix(sky * 0.34 + 0.012 * grain, mirror * 0.95, 0.30 + 0.52 * smoothstep(0.32, 0.62, wet));
        vec4 image = car(vec2(p.x + shake * 0.8 - at.x, -(p.y - at.y) * 1.0 - 0.004) / LONG, go);
        c = mix(c, image.rgb * 0.75, image.a * step(at.y, p.y) * (0.75 - 1.4 * (p.y - at.y)));
        // Lines on the road.
        float dash = step(0.45, fract((p.x + go * 1.35) * 1.4)) * cover(abs(p.y - 0.865) - 0.0045);
        c = mix(c, vec3(0.75, 0.70, 0.62), dash * 0.55);
        c *= 1.0 - 0.55 * exp(-pow((p.y - at.y - 0.002) / 0.013, 2.0)) * smoothstep(0.36, 0.26, abs(p.x - at.x));
        // The lights fall on the ground.
        vec2 f = p - at - vec2(0.30, 0.008);
        c += vec3(1.0, 0.92, 0.72) * 0.55 * step(0.0, f.x) * exp(-f.x * 3.4) * exp(-pow((f.y - f.x * 0.05) / (0.010 + f.x * 0.085), 2.0)) * (0.65 + 0.7 * wet);
        f = p - at + vec2(0.30, -0.012);
        c += vec3(1.0, 0.08, 0.12) * 0.55 * exp(-abs(f.x + 0.02) * 9.0) * exp(-abs(f.y) * 18.0) * step(f.x, 0.10) * (0.6 + 0.7 * wet);
    }
    vec4 it = car((p - at) / LONG, go);
    c = mix(c, it.rgb, it.a);
    vec2 beam = p - at - vec2(0.305, -0.057);
    c += vec3(1.0, 0.92, 0.72) * (0.16 * step(0.0, beam.x) * exp(-beam.x * 3.2) * smoothstep(1.0, 0.2, abs(beam.y - beam.x * 0.06) / (0.008 + beam.x * 0.13)) + 0.45 * exp(-length(beam) * 42.0));
    vec2 back = p - at + vec2(0.302, 0.066);
    c += vec3(1.0, 0.08, 0.12) * 0.50 * exp(-length(back * vec2(1.0 - 0.6 * fast * step(back.x, 0.0), 1.0)) * 30.0);
    // Spray behind the wheels.
    vec2 m = p - at + vec2(0.23, 0.004);
    c += vec3(0.55, 0.50, 0.70) * step(m.x, 0.0) * exp(m.x * (9.0 - 4.0 * fast)) * exp(-abs(m.y + 0.012) * 46.0) * noise(vec2(m.x * 34.0 + mod(go * 60.0, 997.0), m.y * 60.0 - time * 9.0)) * (0.35 + 0.5 * fast);
    // Rain, slanted by the speed.
    for (int i = 0; i < 2; i++) {
        float n = float(i), s = 46.0 + 34.0 * n;
        vec2 g = vec2((p.x + p.y * (0.22 + 0.35 * fast)) * s, p.y * 3.2 + time * (3.2 + n));
        float col = floor(g.x), h = hash(vec2(col, n));
        g.y += h * 17.0;
        float drop = step(1.0 - 0.55 * rain, hash(vec2(col, floor(g.y) + n * 7.0))) * smoothstep(0.55, 1.0, fract(g.y)) * (1.0 - smoothstep(0.04, 0.12, abs(fract(g.x) - 0.5)));
        c += vec3(0.62, 0.66, 0.90) * drop * (0.24 - 0.09 * n);
    }
    vec2 o = uv - 0.5;
    return vec4(c * (1.10 - 0.8 * dot(o, o)), 1.0);
}
