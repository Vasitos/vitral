uniform vec3 sky;         // color = 0.05 0.04 0.16 Sky
uniform vec3 haze;        // color = 0.75 0.16 0.52 Haze
uniform vec3 neon;        // color = 0.20 0.85 1.00 Neon
uniform float traffic;    // 0..3 = 1 Traffic
uniform float reflection; // 0..1 = 0.75 Reflection on the street

const float GROUND = 0.80;
float random(float n) { return fract(sin(n * 127.1) * 43758.5453); }
float random2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float soft(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(random2(i), random2(floor(i + vec2(1.5, 0.5))), f.x), mix(random2(floor(i + vec2(0.5, 1.5))), random2(floor(i + 1.5)), f.x), f.y);
}
vec3 signboard(float n) { return n < 0.33 ? neon : n < 0.66 ? vec3(1.0, 0.25, 0.65) : vec3(1.0, 0.70, 0.25); }

// A lot of row `n`: which one it is, where `x` falls in it, its margin and its roof.
vec4 lot(float x, float n) {
    x = x / (0.075 + 0.045 * n) + n * 13.7;
    float which = floor(x), f = fract(x), r2 = random(which * 1.7 + n * 31.0);
    float tall = (0.50 - 0.115 * n) * (0.45 + 0.55 * random(which + n * 57.0));
    // Some end in a narrower floor.
    return vec4(which, f, 0.04 + 0.10 * r2, GROUND - tall + (abs(f - 0.5) > 0.26 ? 0.035 * step(0.45, r2) : 0.0));
}

vec3 scene(vec2 p) {
    // The closest building here: what it hides is not worked out.
    int first = -1;
    if (p.y > 0.29) for (int i = 2; i >= 0 && first < 0; i--) {
        vec4 l = lot(p.x, float(i));
        if (l.y > l.z && l.y < 1.0 - l.z && p.y >= l.w) first = i;
    }
    // Two flashes and no more: fast flicker can hurt someone with photosensitivity.
    float ray = 0.7 * exp(-since * 5.0) + (since > 0.45 ? exp(-(since - 0.45) * 2.6) : 0.0);
    vec3 c = vec3(0);
    if (first < 0) {
    float cloud = soft(vec2(p.x * 2.5 + time * 0.02, p.y * 6.0)) * 0.6 + soft(vec2(p.x * 6.0 - time * 0.03, p.y * 14.0)) * 0.4;
    c = mix(sky, haze * 0.75, smoothstep(0.05, GROUND, p.y) * (0.75 + 0.35 * bass));
    c += (haze * 0.10 + ray * vec3(0.55, 0.60, 0.95)) * smoothstep(0.35, 0.9, cloud) * (1.0 - p.y);
    }
    // The tallest antenna and its glow end at 0.21.
    if (p.y > 0.20) for (int i = max(first, 0); i < 3; i++) {
        float n = float(i);
        float wide = 0.075 + 0.045 * n;
        vec4 l = lot(p.x, n);
        float which = l.x, f = l.y, margin = l.z, roof = l.w;
        float r = random(which + n * 57.0), r2 = random(which * 1.7 + n * 31.0);
        float tall = (0.50 - 0.115 * n) * (0.45 + 0.55 * r);
        // Antenna with its red light.
        if (r > 0.62 && abs(f - 0.5) * wide < 0.0011 && p.y > roof - 0.05) c = sky * 0.5;
        float beacon = length(vec2((f - 0.5) * wide, p.y - roof + 0.05));
        if (r > 0.62) c += vec3(1.0, 0.12, 0.15) * (smoothstep(0.004, 0.001, beacon) + 0.10 * smoothstep(0.022, 0.0, beacon)) * step(0.5, fract(time * 0.5 + r2));
        if (i != first && (f <= margin || f >= 1.0 - margin || p.y < roof)) continue;
        float near = (n + 1.0) / 3.0;
        c = mix(mix(sky, haze, 0.42) * 0.8, sky * 0.38, near) + ray * 0.05;
        c += haze * 0.22 * smoothstep(GROUND - 0.22, GROUND, p.y) * (1.2 - near);
        // Windows: the lit height of each building is a band of the music.
        vec2 v = vec2((f - margin) / (1.0 - 2.0 * margin) * floor(4.0 + 3.0 * r2 + n), (p.y - roof) / (0.0105 + 0.0035 * n));
        vec2 id = floor(v), g = fract(v);
        float glass = smoothstep(0.16, 0.26, g.x) * smoothstep(0.84, 0.74, g.x) * smoothstep(0.22, 0.34, g.y) * smoothstep(0.80, 0.68, g.y);
        float q = random2(id + which * 3.1 + n * 17.0);
        float level = bands[int(mod(which * 5.0 + n * 3.0, 16.0))];
        float rise = step((GROUND - p.y) / tall, level * 1.05);
        float lit = step(0.72, q) * (0.55 + 0.45 * step(0.02, fract(q * 71.0 + time * 0.013)));
        vec3 tone = mix(vec3(1.0, 0.74, 0.42), neon, step(0.93, q));
        c += glass * mix(tone * lit * 0.62, signboard(r2) * (0.35 + 0.65 * q), rise * 0.85) * (0.40 + 0.60 * near);
        // Vertical neon sign.
        if (i > 0 && r2 > 0.52) {
            vec2 s = vec2((f - 0.5) * wide - (0.5 - margin) * wide * (r > 0.5 ? 0.72 : -0.72), p.y - roof - 0.085);
            vec2 d = abs(s) - vec2(0.0085, 0.058);
            float edge = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
            float alive = (0.75 + 0.25 * step(0.06, fract(time * 0.21 + r) + 0.4 * step(0.5, fract(time * 11.0)))) * (0.8 + 0.5 * beat);
            vec3 tube = signboard(random(which + 5.0 + n));
            if (edge < 0.0) c = tube * 0.13;
            float glyph = step(0.42, random2(floor(vec2(s.x * 420.0, s.y * 420.0)) + which)) * step(abs(s.x), 0.0062) * step(0.22, fract(s.y * 60.0)) * step(abs(s.y), 0.050);
            c += tube * alive * (smoothstep(0.0022, 0.0, abs(edge)) + 0.8 * glyph + 0.20 * exp(-max(edge, 0.0) * 75.0));
        }
    }
    // Cars flying between the buildings.
    if (p.y > 0.26 && p.y < 0.67) for (int i = 0; i < 6; i++) {
        float n = float(i), way = mod(n, 2.0) * 2.0 - 1.0;
        if (abs(p.y - 0.30 - 0.065 * n) > 0.034) continue;
        float x = fract(random(n + 3.0) + way * time * traffic * (0.018 + 0.02 * random(n))) * 2.4 - 0.3;
        vec2 d = p - vec2(x, 0.30 + 0.065 * n + 0.004 * sin(time + n * 2.0));
        float tail = smoothstep(0.075, 0.0, -d.x * way) * step(0.0, -d.x * way) * smoothstep(0.0022, 0.0, abs(d.y));
        c += (way > 0.0 ? vec3(1.0, 0.25, 0.25) : vec3(0.75, 0.9, 1.0)) * (tail * 0.7 + smoothstep(0.0045, 0.001, length(d)) + 0.12 * smoothstep(0.03, 0.0, length(d)));
    }
    return c;
}

vec4 effect(vec2 uv) {
    vec2 p = vec2(uv.x * size.x / size.y, uv.y);
    if (p.y < GROUND) return vec4(scene(p), 1.0);
    // The wet street: the same city upside down, stretched and broken by the water.
    float h = p.y - GROUND;
    float wave = soft(vec2(p.x * 9.0, h * 90.0 / (0.25 + h * 4.0) - time * 1.4)) - 0.5;
    vec2 q = vec2(p.x + wave * (0.006 + 0.10 * h), GROUND - 0.002 - h * 2.6 - wave * 0.05);
    float puddle = smoothstep(0.25, 0.75, soft(vec2(p.x * 3.0, h * 26.0)));
    vec3 c = scene(q) * reflection * mix(0.45, 1.0, puddle) * (1.0 - h * 1.8);
    return vec4(c + sky * 0.35 + neon * 0.10 * exp(-h * 60.0), 1.0);
}
