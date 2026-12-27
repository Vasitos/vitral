// A pond seen from above. Click the water to feed the koi: they all go there.
uniform float amount;  // 1..9 = 7 Koi
uniform float speed;   // 0..2 = 0.7 Speed
uniform vec3 water;    // color = 0.03 0.22 0.27 Water
uniform vec3 light;    // color = 0.35 0.85 0.75 Light in the water

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(floor(i + vec2(1.5, 0.5))), f.x), mix(hash(floor(i + vec2(0.5, 1.5))), hash(floor(i + vec2(1.5, 1.5))), f.x), f.y);
}

// Bright lines that sunlight draws on the bottom.
float caustic(vec2 p, float t) {
    float v = 0.0;
    for (int i = 0; i < 3; i++) {
        p += vec2(sin(p.y * 1.7 + t), cos(p.x * 1.9 - t * 0.8)) * 0.55;
        v += abs(sin(p.x + t * 0.3) * cos(p.y - t * 0.2));
        p = p * 1.35 + 1.7;
    }
    return pow(1.0 - v / 3.0, 5.0);
}

float hungry() { return smoothstep(0.2, 2.5, since) * (1.0 - smoothstep(7.0, 11.0, since)); }

vec2 path(float n, float t) {
    float a = t * (0.16 + 0.05 * hash(vec2(n, 3.0))) + n * 2.4;
    vec2 p = vec2(0.80 * sin(a) + 0.12 * sin(a * 2.3 + n), 0.40 * sin(a * 1.31 + n * 1.7) + 0.06 * cos(a * 2.7));
    float r = t * 0.7 + n * 0.9;
    vec2 food = (touch - 0.5) * vec2(size.x / size.y, 1.0) + vec2(cos(r), sin(r)) * (0.09 + 0.02 * n);
    return mix(p, food, hungry());
}

// Half the width of the body, from the tail (-1) to the nose (1).
float body(float x) { return 0.235 * sqrt(max(1.0 - x, 0.0)) * smoothstep(-1.15, 0.55, x) * (1.0 + 0.12 * x); }

// Color and opacity of a fish; `q` is measured in fish.
vec4 fish(vec2 q, float n, float t) {
    float tail = 1.0 - smoothstep(-1.0, 0.7, q.x);
    q.y += sin(q.x * 2.6 + t * 5.0 + n * 2.0) * 0.13 * tail * (1.0 + tail);
    vec3 white = vec3(1.0, 0.95, 0.9);
    vec3 paint = mix(vec3(1.0, 0.33, 0.08), vec3(0.95, 0.12, 0.08), hash(vec2(n, 7.0)));
    if (mod(n, 4.0) == 2.0) paint = vec3(1.0, 0.68, 0.15);
    float spots = smoothstep(0.42, 0.5, noise(q * vec2(2.1, 2.8) + n * 9.1) + 0.12 * smoothstep(0.3, 0.8, q.x));
    vec3 color = mix(white, paint, spots);
    float black = smoothstep(0.66, 0.7, noise(q * vec2(3.4, 4.0) + n * 3.7));
    color = mix(color, vec3(0.07, 0.08, 0.12), black * step(2.0, mod(n, 3.0)));
    float w = body(q.x), d = abs(q.y) - w;
    // Rounder in the middle, and scales.
    color *= 0.72 + 0.35 * (1.0 - smoothstep(0.0, 1.0, abs(q.y) / max(w, 0.01)));
    color *= 0.96 + 0.06 * sin(q.x * 60.0) * sin(q.y * 60.0);
    float solid = 1.0 - smoothstep(-0.012, 0.012, d);
    solid *= step(-1.02, q.x) * step(q.x, 1.0);
    // Fins: thin, almost see-through.
    float flap = 0.10 * sin(t * 3.0 + n);
    vec2 f = vec2(q.x - 0.42, abs(q.y) - 0.24);
    f = mat2(0.80, -0.60, 0.60, 0.80) * f;
    float side = 1.0 - smoothstep(0.75, 1.0, length((f + vec2(0.13, 0.02 + flap * 0.3)) / vec2(0.21, 0.09)));
    float k = -q.x - 0.82;
    float back = step(0.0, k) * (1.0 - smoothstep(0.62, 0.78, k)) * (1.0 - smoothstep(0.8, 1.0, abs(q.y) / (0.05 + k * 0.52)));
    back *= 0.55 + 0.45 * smoothstep(0.02, 0.22, abs(q.y) + 0.12 - k * 0.15);
    float fins = max(side, back) * 0.62 * (0.75 + 0.25 * sin(atan(q.y, k + 0.2) * 40.0));
    vec3 c = mix(mix(white, paint, 0.45), color, solid);
    float eye = 1.0 - smoothstep(0.022, 0.034, length(vec2(q.x - 0.74, abs(q.y) - 0.085)));
    c = mix(c, vec3(0.03), eye);
    return vec4(c, max(solid, fins));
}

// A lily pad: a leaf with a notch, and sometimes a flower.
vec4 pad(vec2 p, vec2 at, float r, float turn, float flower) {
    p -= at;
    float d = length(p);
    if (d > r * 1.05) return vec4(0);
    float a = atan(p.y, p.x) + turn;
    a = mod(a + 3.14159, 6.28318) - 3.14159;
    float edge = r * (1.0 + 0.012 * sin(a * 3.0 + turn) + 0.006 * sin(a * 7.0));
    float leaf = (1.0 - smoothstep(edge - 0.003, edge + 0.001, d)) * smoothstep(0.0, 0.004, (abs(a) - 0.16 * smoothstep(0.0, 1.0, d / r)) * d);
    vec3 c = mix(vec3(0.07, 0.30, 0.13), vec3(0.20, 0.52, 0.19), d / r);
    c += 0.05 * smoothstep(0.93, 1.0, cos(a * 11.0)) + 0.10 * smoothstep(0.86, 0.97, d / r);
    if (flower > 0.0) {
        for (int i = 0; i < 3; i++) {
            float s = flower * (1.0 - float(i) * 0.27);
            float petal = s * (0.62 + 0.38 * abs(cos(a * 4.0 + float(i) * 0.8)));
            float inside = 1.0 - smoothstep(petal - 0.004, petal, d);
            c = mix(c, mix(vec3(1.0, 0.93, 0.96), vec3(0.98, 0.52, 0.72), d / s) * (0.86 + 0.07 * float(i)), inside);
            leaf = max(leaf, inside);
        }
        c = mix(c, vec3(1.0, 0.8, 0.25), 1.0 - smoothstep(flower * 0.16, flower * 0.2, d));
    }
    return vec4(c, leaf);
}

vec4 effect(vec2 uv) {
    float ratio = size.x / size.y, t = time * speed;
    vec2 p = (uv - 0.5) * vec2(ratio, 1.0);
    // The leaves go on top: under them there is nothing to work out.
    float bob = 0.004 * sin(time * 0.6), x = ratio * 0.5;
    vec4 pads[7];
    float open = 1.0;
    pads[0] = pad(p, vec2(-x + 0.13, -0.36 + bob), 0.150, 0.6, 0.075); open *= 1.0 - pads[0].a;
    pads[1] = pad(p, vec2(-x + 0.36, -0.44 - bob), 0.095, 2.6, 0.0); open *= 1.0 - pads[1].a;
    pads[2] = pad(p, vec2(-x + 0.05, -0.13 - bob), 0.080, 4.4, 0.0); open *= 1.0 - pads[2].a;
    pads[3] = pad(p, vec2(x - 0.16, 0.34 - bob), 0.165, 3.6, 0.085); open *= 1.0 - pads[3].a;
    pads[4] = pad(p, vec2(x - 0.40, 0.43 + bob), 0.105, 1.2, 0.0); open *= 1.0 - pads[4].a;
    pads[5] = pad(p, vec2(x - 0.06, 0.09 + bob), 0.090, 5.3, 0.0); open *= 1.0 - pads[5].a;
    pads[6] = pad(p, vec2(x - 0.12, -0.45 + bob), 0.110, 2.0, 0.055); open *= 1.0 - pads[6].a;
    vec3 c = vec3(0);
    if (open > 0.0) {
    // Rings where the water was touched, and where drops fall by themselves.
    vec2 away = p - (touch - 0.5) * vec2(ratio, 1.0);
    float d = length(away), front = since * 0.32;
    float ring = sin((d - front) * 85.0) * exp(-abs(d - front) * 16.0) * exp(-since * 0.7) * step(since, 8.0);
    for (int i = 0; i < 2; i++) {
        float n = float(i), s = time * 0.23 + n * 0.5, born = floor(s), age = fract(s) * 4.0;
        vec2 at = (vec2(hash(vec2(born, n)), hash(vec2(born, n + 5.0))) - 0.5) * vec2(ratio, 1.0);
        float e = length(p - at), f = age * 0.10;
        ring += 0.35 * sin((e - f) * 110.0) * exp(-abs(e - f) * 30.0) * exp(-age * 1.2);
    }
    vec2 w = p + vec2(sin(p.y * 9.0 + time * 0.7), cos(p.x * 8.0 - time * 0.6)) * 0.004 + (d > 0.001 ? away / d : vec2(0)) * ring * 0.012;

    c = water * (0.75 + 0.55 * noise(w * 3.0 + 4.0)) * (1.15 - 0.55 * dot(p, p));
    float stones = noise(w * 14.0) * noise(w * 6.0 + 9.0);
    c += water * stones * 0.7;
    vec3 shine = light * caustic(w * 4.2, time * 0.45);
    c += shine * (0.16 + 0.22 * bass);

    int count = int(amount + 0.5);
    float shadow = 1.0;
    vec4 all = vec4(0);
    for (int i = 0; i < count; i++) {
        float n = float(i), big = 0.094 + 0.056 * hash(vec2(n, 1.0));
        vec2 at = path(n, t), q = w - at, u = q - vec2(0.018, 0.034);
        // Most of the water is far from this one.
        bool shaded = dot(u, u) < big * big * 3.2, there = dot(q, q) < big * big * 3.2;
        if (!shaded && !there) continue;
        vec2 dir = normalize(path(n, t + 0.12) - at + 1e-5), side = vec2(-dir.y, dir.x);
        if (shaded) shadow *= 1.0 - 0.42 * fish(vec2(dot(u, dir), dot(u, side)) / big, n, t).a;
        if (!there) continue;
        vec4 f = fish(vec2(dot(q, dir), dot(q, side)) / big, n, t);
        f.a *= 0.94;
        all = vec4(f.rgb * (0.85 + 0.2 * light) + shine * 0.10, 1.0) * f.a + all * (1.0 - f.a);
    }
    c = c * shadow * (1.0 - all.a) + all.rgb;
    // Food sinking.
    if (since < 5.0 && d < 0.2) for (int i = 0; i < 6; i++) {
        float n = float(i);
        vec2 at = vec2(cos(n * 2.4), sin(n * 2.4)) * (0.02 + 0.012 * n) * (1.0 + since * 0.1);
        c = mix(c, vec3(0.75, 0.5, 0.25), (1.0 - smoothstep(0.004, 0.006, length(away - at))) * (1.0 - smoothstep(2.5, 5.0, since)));
    }
    c += light * ring * 0.10;
    c += vec3(0.8, 1.0, 1.0) * smoothstep(0.55, 1.0, ring) * 0.25;

    vec2 u = p - vec2(0.012, 0.02);
    float shade = 0.0;
    shade = max(shade, 1.0 - smoothstep(0.12, 0.16, length(u - vec2(-x + 0.13, -0.36))));
    shade = max(shade, 1.0 - smoothstep(0.13, 0.18, length(u - vec2(x - 0.16, 0.34))));
    shade = max(shade, 1.0 - smoothstep(0.08, 0.12, length(u - vec2(x - 0.12, -0.45))));
    c *= 1.0 - 0.4 * shade;
    }
    for (int i = 0; i < 7; i++) c = mix(c, pads[i].rgb, pads[i].a);
    return vec4(c * (1.05 - 0.35 * dot(p, p)), 1.0);
}
