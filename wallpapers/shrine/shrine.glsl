uniform vec3 night;   // color = 0.10 0.08 0.26 Sky, top
uniform vec3 dusk;    // color = 0.95 0.42 0.50 Sky, bottom
uniform vec3 moon;    // color = 1.00 0.90 0.78 Moon
uniform vec3 wood;    // color = 0.86 0.17 0.14 Torii
uniform vec3 lantern; // color = 1.00 0.62 0.25 Lanterns

const float WATER = 0.70;
float random(float n) { return fract(sin(n * 91.17) * 43758.5453); }
float random2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float soft(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(random2(i), random2(floor(i + vec2(1.5, 0.5))), f.x), mix(random2(floor(i + vec2(0.5, 1.5))), random2(floor(i + 1.5)), f.x), f.y);
}
float box(vec2 p, vec2 m) { vec2 d = abs(p) - m; return max(d.x, d.y); }

vec3 scene(vec2 p) {
    vec3 c = mix(night, dusk, pow(smoothstep(0.0, WATER, p.y), 1.7));
    vec2 e = floor(p * 80.0); float s = random2(e);
    if (s > 0.93 && p.y < 0.42) c += vec3(1.0, 0.95, 0.9) * smoothstep(0.02 + (s - 0.93), 0.0, length(fract(p * 80.0) - 0.5)) * smoothstep(0.42, 0.0, p.y) * (0.6 + 0.4 * sin(time * 1.3 + s * 800.0) + treble);
    // The moon, huge, behind the torii.
    vec2 l = p - vec2(0.0, 0.375); float d = length(l), R = 0.225;
    c += moon * 0.34 * exp(-max(d - R, 0.0) * 6.0) * (0.75 + 0.7 * bass);
    float spots = d < R ? soft(l * 13.0 + 5.0) * 0.6 + soft(l * 27.0) * 0.4 : 0.0;
    c = mix(c, moon * (0.86 + 0.16 * smoothstep(0.35, 0.65, spots)), smoothstep(R, R - 0.003, d));
    // Thin clouds that cross it.
    float cloud = p.y < 0.12 ? 0.0 : soft(vec2(p.x * 2.6 - time * 0.012, p.y * 22.0)) * 0.6 + soft(vec2(p.x * 6.0 - time * 0.02, p.y * 44.0)) * 0.4;
    c = mix(c, mix(night, dusk, 0.62) * 1.05, smoothstep(0.56, 0.86, cloud) * smoothstep(0.12, 0.36, p.y) * 0.62);
    // Hills with mist.
    if (p.y > WATER - 0.17) for (int i = 0; i < 3; i++) {
        float n = float(i);
        float top = WATER - (0.155 - 0.045 * n) * (0.35 + 0.65 * soft(vec2(p.x * (1.7 + n) + n * 9.0 + 3.0, n))) - 0.006 * soft(vec2(p.x * 60.0, n)) * n;
        vec3 hill = mix(mix(night, dusk, 0.55), night * 0.75, (n + 1.0) / 3.0);
        hill = mix(hill, dusk * 0.85, smoothstep(top, WATER + 0.02, p.y) * (0.65 - 0.15 * n));
        c = mix(c, hill, smoothstep(top, top + 0.0025, p.y));
    }
    return c;
}
// The torii, standing in the water. Negative inside.
float torii(vec2 p) {
    float x = abs(p.x), y = p.y;
    float curve = 0.050 * pow(x / 0.36, 2.4);
    float d = box(vec2(x - 0.205 - (y - 0.70) * 0.045, y - 0.53), vec2(0.0165, 0.230));
    d = min(d, box(vec2(x, y - 0.292 + curve), vec2(0.335 + (0.292 - y) * 0.35, 0.0165)));
    d = min(d, box(vec2(x, y - 0.322 + curve * 0.85), vec2(0.300, 0.0125)));
    d = min(d, box(vec2(x, y - 0.408), vec2(0.262, 0.0135)));
    d = min(d, box(vec2(x, y - 0.365), vec2(0.0165, 0.040)));
    d = min(d, box(vec2(x - 0.198, y - 0.735), vec2(0.026, 0.028)));
    return d;
}
vec3 withTorii(vec3 c, vec2 p) {
    if (abs(p.x) > 0.45 || p.y < 0.17) return c;
    float d = torii(p);
    if (d > 0.0012) return c;
    vec3 m = wood * (0.34 + 0.22 * smoothstep(0.75, 0.25, p.y)) + lantern * 0.16 * smoothstep(0.50, 0.72, p.y) * (0.7 + bass);
    m *= 0.88 + 0.16 * soft(vec2(p.x * 160.0, p.y * 14.0));
    if (p.y < 0.310 - 0.050 * pow(abs(p.x) / 0.36, 2.4)) m = night * 0.42;
    if (abs(p.x) > 0.16 && p.y > 0.700) m = night * 0.5;
    m += moon * 0.55 * smoothstep(0.0045, 0.0, -d) * smoothstep(0.75, 0.35, p.y);
    // Central plaque.
    if (box(vec2(p.x, p.y - 0.365), vec2(0.0135, 0.026)) < 0.0) m = mix(lantern * 0.95, night * 0.4, step(0.0095, abs(p.x)));
    return mix(c, m, smoothstep(0.0012, -0.0008, d));
}

vec4 effect(vec2 uv) {
    vec2 p = vec2((uv.x - 0.5) * size.x / size.y, uv.y);
    vec3 c;
    float h = p.y - WATER;
    if (h < 0.0) c = withTorii(scene(p), p);
    else {
        float wave = soft(vec2(p.x * 6.0 + time * 0.10, h * 60.0 / (0.25 + 3.0 * h) - time * 0.55)) - 0.5;
        float shift = wave * (0.004 + 0.085 * h) * (1.0 + bass);
        vec2 q = vec2(p.x + shift, WATER - h * 1.45 - wave * 0.06 * smoothstep(0.0, 0.1, h));
        c = withTorii(scene(q), vec2(q.x, WATER + 0.03 - (h - 0.03) * 1.45)) * (0.80 - 0.75 * h) + night * 0.12;
        // The moon's path.
        c += moon * 0.22 * smoothstep(0.25, 0.0, abs(p.x + shift * 3.0)) * smoothstep(0.15, 0.42, wave + 0.1);
        if (h < 0.063) c = withTorii(c, p);
    }
    // Lanterns on the water: each follows a band, and all of them the click.
    float click = exp(-since * 0.8);
    for (int i = 0; i < 9; i++) {
        float n = float(i), near = n / 8.0;
        float x = mod(random(n + 1.0) * 2.4 + n * 0.77 + time * 0.0045 * (0.6 + near), 2.4) - 1.2;
        float y = mix(0.735, 0.955, near) + 0.003 * sin(time * 0.9 + n * 2.0), k = mix(0.42, 1.25, near);
        float light = 0.62 + 0.85 * bands[int(mod(n * 3.0, 14.0))] + 0.9 * click + 0.06 * sin(time * 7.0 + n * 5.0);
        vec2 q = (p - vec2(x, y)) / k;
        if (abs(q.x) > 0.17 || abs(q.y) > 0.20) continue;
        float body = box(q - vec2(0.0, -0.022), vec2(0.0170 - q.y * 0.08, 0.0230));
        c += lantern * 0.30 * light * exp(-length(q * vec2(1.0, 0.85) + vec2(0.0, 0.02)) * 24.0);
        // Its reflection.
        float below = q.y - 0.008, shake = 0.004 * sin(q.y * 300.0 - time * 3.0 + n);
        if (below > 0.0) c += lantern * 0.62 * light * smoothstep(0.019, 0.006, abs(q.x + shake)) * exp(-below * 26.0) * (0.6 + 0.4 * sin(q.y * 420.0 - time * 4.0));
        vec3 paper = mix(lantern, vec3(1.0, 0.93, 0.72), smoothstep(0.024, 0.0, length(q - vec2(0.0, -0.018)))) * (0.55 + 0.45 * light);
        paper *= 1.0 - 0.45 * smoothstep(0.0020, 0.0008, abs(body + 0.002)) - 0.22 * smoothstep(0.0012, 0.0, abs(q.x));
        c = mix(c, paper, smoothstep(0.0008, -0.0008, body));
        c = mix(c, night * 0.30, smoothstep(0.001, -0.0005, box(q - vec2(0.0, 0.0035), vec2(0.0225, 0.0035))));
    }
    return vec4(c, 1.0);
}
