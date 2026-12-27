// A valley with the light of your own time of day. Click the sky and the birds, or the fireflies, come out.
uniform float moment;  // -1..24 = -1 Hour (-1: the real one)
uniform vec3 forest;   // color = 0.10 0.27 0.26 Forest

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(floor(i + vec2(1.5, 0.5))), f.x), mix(hash(floor(i + vec2(0.5, 1.5))), hash(floor(i + vec2(1.5, 1.5))), f.x), f.y);
}
float cloud(vec2 p) {
    float v = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) { v += a * noise(p); p = p * 2.03 + 3.1; a *= 0.5; }
    return v;
}
float cover(float d) { return 1.0 - smoothstep(-0.0008, 0.0012, d); }

// Height of a pine forest over its hill, `s` trees wide.
float pines(float x, float y, float s, float tall, float n) {
    float d = 1e3;
    if (y > tall * 1.2) return d;
    for (int i = -1; i <= 1; i++) {
        float id = floor(floor(x * s) + float(i) + 0.5), h = hash(vec2(id, n));
        float at = (id + 0.5 + (h - 0.5) * 0.7) / s, height = tall * (0.55 + 0.6 * hash(vec2(id, n + 3.0)));
        float up = y / height, tier = fract(up * 5.0);
        float w = height * 0.24 * (1.05 - up) * (0.62 + 0.5 * (1.0 - tier));
        d = min(d, max(abs(x - at + 0.004 * up * sin(time * 0.7 + h * 9.0)) - w, y - height));
    }
    return d;
}

vec4 effect(vec2 uv) {
    float ratio = size.x / size.y, h = moment < 0.0 ? hour : moment;
    vec2 p = vec2((uv.x - 0.5) * ratio, 0.5 - uv.y); // y goes up
    // How much of day, of night, and of the red of dawn and dusk there is.
    float high = sin((h - 6.0) / 12.0 * 3.14159);
    float day = smoothstep(-0.12, 0.35, high), dusk = exp(-pow(high * 3.2 - 0.1, 2.0)), dark = 1.0 - smoothstep(-0.35, 0.05, high);
    vec3 top = mix(vec3(0.02, 0.03, 0.10), vec3(0.16, 0.42, 0.78), day);
    vec3 low = mix(vec3(0.07, 0.11, 0.25), vec3(0.62, 0.82, 0.93), day);
    vec3 red = h < 12.0 ? vec3(1.0, 0.58, 0.46) : vec3(1.0, 0.42, 0.26);
    top = mix(top, vec3(0.24, 0.18, 0.42), dusk * 0.7);
    low = mix(low, red, dusk * 0.85);
    vec3 c = mix(low, top, smoothstep(-0.10, 0.48, p.y));

    vec3 white = mix(vec3(0.10, 0.13, 0.26), vec3(1.0), day);
    // Hills, from the closest: what it hides is not worked out. The further, the more they take the color of the air.
    vec3 air = mix(low, white, 0.12), front = vec3(0);
    float left = 1.0;
    for (int i = 5; i >= 0 && left > 0.004; i--) {
        float n = float(i), near = n / 5.0, s = 1.1 + n * 0.45;
        float hill = mix(0.09, -0.40, near) + (0.30 - 0.21 * near) * (noise(vec2(p.x * s * 1.6 + n * 13.7, n)) - 0.40);
        if (i < 2) hill += 0.05 * noise(vec2(p.x * 9.0 + n * 5.0, 2.0)) + 0.015 * noise(vec2(p.x * 40.0, n));
        float y = p.y - hill, d = y;
        // Inside the hill its trees change nothing.
        if (i > 1 && y > -0.0008) d = min(d, pines(p.x + n * 3.0, y + 0.006, 74.0 - 11.0 * n, 0.024 + 0.021 * (n - 1.0), n));
        float a = cover(d);
        if (a <= 0.0) continue;
        vec3 tone = mix(forest * 1.25, forest * 0.32, near) * (mix(vec3(0.16, 0.20, 0.42), vec3(1.15), day) + red * dusk * 0.35);
        // Snow on the mountains at the back.
        if (i < 2) tone = mix(tone, white * 0.92, smoothstep(0.05, 0.13, p.y + 0.05 * noise(p * 30.0) - 0.03 * n) * 0.65);
        tone = mix(tone, air, pow(1.0 - near, 1.5) * 0.74);
        // Mist rising between them.
        if (i < 5) {
            float fog = smoothstep(0.35, 0.8, cloud(vec2(p.x * 2.5 - time * 0.012 * (1.0 + n * 0.3), p.y * 7.0 + n * 4.0)));
            tone = mix(tone, air, smoothstep(0.0, -0.10, y) * (1.0 - near) * (0.32 + 0.4 * dusk) * fog * 0.75);
        }
        front += left * a * tone;
        left *= 1.0 - a;
    }
    if (left > 0.004) {
        // Sun and moon go across once each.
        float a = (h - 6.0) / 12.0, b = fract((h - 18.0) / 24.0) * 2.0;
        vec2 sun = vec2(mix(-0.75, 0.75, a), -0.02 + 0.40 * sin(a * 3.14159)), moon = vec2(mix(-0.75, 0.75, b), -0.02 + 0.38 * sin(b * 3.14159));
        vec3 shine = mix(vec3(1.0, 0.95, 0.80), red + 0.12, dusk);
        float ds = length(p - sun), dm = length(p - moon);
        c += shine * (0.35 * exp(-ds * 5.0) + 0.25 * exp(-ds * 18.0)) * smoothstep(-0.25, 0.0, high);
        c = mix(c, shine * 1.1, cover(ds - 0.042) * step(-0.3, high));
        if (dark > 0.0) {
            vec2 g = floor(uv * size / 3.0);
            float s = hash(g * 0.731 + g.yx * 1.317);
            c += step(0.9972, s) * dark * (0.55 + 0.45 * sin(time * (1.0 + s * 3.0) + s * 900.0)) * smoothstep(-0.05, 0.25, p.y);
            float way = exp(-pow((p.y - 0.22 - p.x * 0.28) * 5.0, 2.0)) * cloud(p * 5.0 + 3.0);
            c += vec3(0.20, 0.22, 0.42) * way * dark * 0.75;
            c += vec3(0.55, 0.65, 0.95) * 0.20 * exp(-dm * 7.0) * dark;
            float craters = 0.86 + 0.14 * noise((p - moon) * 60.0);
            c = mix(c, vec3(0.95, 0.96, 1.0) * craters, cover(dm - 0.034) * dark);
        }
        float k = cloud(vec2(p.x * 1.9 + time * 0.008, p.y * 5.0 + 1.0));
        float puff = smoothstep(0.48, 0.80, k) * smoothstep(-0.05, 0.12, p.y);
        c = mix(c, mix(white, red * 1.05, dusk * 0.75), puff * (0.30 + 0.5 * day));

        // Rays of a low sun.
        float ray = noise(vec2(atan(p.y - sun.y, p.x - sun.x) * 9.0, time * 0.05)) * exp(-ds * 1.8) * dusk * step(-0.2, high);
        c += red * ray * 0.22;
    }
    c = c * left + front;

    // A cabin with its lights on at night, and smoke.
    vec2 q = (p - vec2(0.43, -0.292)) / 0.052;
    if (abs(q.x) < 5.0 && q.y > -4.0 && q.y < 9.0) {
    float wall = max(abs(q.x) - 0.9, abs(q.y - 0.45) - 0.5), roof = max(abs(q.x) * 0.62 + q.y - 1.72, 0.90 - q.y), pipe = max(abs(q.x - 0.5) - 0.11, abs(q.y - 1.45) - 0.35);
    vec3 dim = mix(vec3(0.17, 0.20, 0.38), vec3(1.0), day) + red * dusk * 0.3;
    c = mix(c, vec3(0.30, 0.22, 0.20) * dim, cover(pipe * 0.052));
    c = mix(c, vec3(0.42, 0.26, 0.17) * dim * (0.85 + 0.15 * step(0.5, fract(q.y * 5.0))), cover(wall * 0.052));
    c = mix(c, mix(vec3(0.27, 0.15, 0.14), vec3(0.85), 0.12) * dim, cover(roof * 0.052));
    float on = 1.0 - smoothstep(0.05, 0.5, high);
    vec2 v = vec2(abs(q.x) - 0.45, q.y - 0.5);
    float pane = max(abs(v.x), abs(v.y)) - 0.20;
    vec3 fire = vec3(1.0, 0.72, 0.32) * (0.92 + 0.08 * sin(time * 7.0) * sin(time * 4.3));
    c = mix(c, mix(vec3(0.22, 0.32, 0.42) * dim, fire, on), cover(pane * 0.052));
    c += fire * on * 0.26 * exp(-length(q - vec2(0.0, 0.4)) * 0.75);
    float up = q.y - 1.8;
    if (up > 0.0 && up < 7.0) {
        float x = q.x - 0.5 - 0.10 * up * up * 0.4 - 0.25 * sin(up * 1.3 - time * 0.7) * smoothstep(0.0, 2.0, up);
        c = mix(c, mix(vec3(0.42, 0.45, 0.58), vec3(1.0), day), exp(-pow(x / (0.13 + 0.12 * up), 2.0)) * (1.0 - up / 7.0) * 0.42 * noise(vec2(x * 3.0, up * 1.6 - time * 0.9)));
    }

    }

    // Birds by day and fireflies at night; more of them after a click.
    float call = smoothstep(0.0, 1.0, since) * (1.0 - smoothstep(9.0, 14.0, since));
    if (high > 0.1 && p.y > 0.12) for (int i = 0; i < 12; i++) {
        float n = float(i);
        if (n >= 4.0 + 8.0 * call) break;
        vec2 g = p - vec2(mod(time * (0.030 + 0.004 * hash(vec2(n, 1.0))) + n * 0.21, 2.2) - 1.1, 0.17 + 0.13 * hash(vec2(n, 2.0)) + 0.012 * sin(time * 0.7 + n));
        g /= 0.011 + 0.006 * hash(vec2(n, 4.0));
        float flap = 0.35 + 0.45 * sin(time * (4.0 + n * 0.2) + n * 2.0);
        float wing = abs(g.y - flap * abs(g.x) * (1.6 - abs(g.x)) + 0.1) - 0.14 * (1.0 - abs(g.x));
        c = mix(c, forest * 0.4, (1.0 - smoothstep(0.0, 0.12, wing)) * step(abs(g.x), 1.0) * smoothstep(0.1, 0.4, high));
    }
    if (dark > 0.0 && p.y < -0.05) for (int i = 0; i < 22; i++) {
        float n = float(i), s = hash(vec2(n, 6.0));
        vec2 f = p - vec2((hash(vec2(n, 7.0)) - 0.5) * ratio + 0.05 * sin(time * 0.31 * (1.0 + s) + n), -0.33 + 0.15 * hash(vec2(n, 8.0)) + 0.04 * sin(time * 0.43 + n * 3.0));
        if (abs(f.y) > 0.11) continue;
        float glow = max(sin(time * (0.6 + s) + n * 5.0), 0.0) + 0.6 * call + 0.6 * beat;
        c += vec3(0.80, 1.0, 0.35) * dark * glow * (0.9 * exp(-length(f) * 420.0) + 0.16 * exp(-length(f) * 70.0));
    }
    return vec4(c * (1.0 - 0.25 * smoothstep(0.5, 1.1, length(p))), 1.0);
}
