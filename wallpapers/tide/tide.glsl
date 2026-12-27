// The sea at the end of the day. Click the water and a dolphin jumps.
uniform float waves;   // 0..2 = 1 Waves
uniform vec3 sky;      // color = 0.16 0.16 0.42 Sky
uniform vec3 glow;     // color = 1.0 0.45 0.28 Sunset
uniform vec3 sun;      // color = 1.0 0.86 0.55 Sun

const float H = 0.54; // the horizon

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(floor(i + vec2(1.5, 0.5))), f.x), mix(hash(floor(i + vec2(0.5, 1.5))), hash(floor(i + vec2(1.5, 1.5))), f.x), f.y);
}
float cloud(vec2 p) {
    float v = 0.0, a = 0.5;
    for (int i = 0; i < 5; i++) { v += a * noise(p); p = p * 2.03 + 3.1; a *= 0.5; }
    return v;
}

// `y` goes up from the horizon.
vec3 heaven(float x, float y) {
    vec3 c = mix(glow, sky, smoothstep(0.0, 0.42, y));
    c = mix(c, sky * 0.45, smoothstep(0.3, 0.62, y));
    float d = length(vec2(x, y - 0.075));
    c += sun * (0.55 * exp(-d * 5.0) + 0.35 * exp(-d * 16.0));
    float k = cloud(vec2(x * 1.7 + time * 0.006, y * 7.5 + 2.0));
    float band = smoothstep(0.46, 0.78, k) * smoothstep(0.02, 0.12, y);
    vec3 lit = mix(sky * 0.8 + glow * 0.25, glow * 1.05 + 0.10, exp(-d * 2.6));
    c = mix(c, lit, band * 0.75);
    c += sun * smoothstep(0.50, 0.58, k) * (1.0 - smoothstep(0.58, 0.72, k)) * exp(-d * 4.0) * 0.35 * smoothstep(0.02, 0.1, y);
    return c;
}

// Height and slope of the water: waves that cross, smaller each time.
vec3 swell(vec2 p) {
    float h = 0.0, a = 1.0;
    vec2 s = vec2(0);
    float angle = 0.0;
    for (int i = 0; i < 6; i++) {
        vec2 d = vec2(sin(angle), cos(angle));
        float f = 0.8 * pow(1.62, float(i)), w = dot(p, d) * f + time * sqrt(f) * 1.15;
        float e = exp(sin(w) - 1.0);
        h += a * e;
        s += a * e * cos(w) * f * d;
        a *= 0.60;
        angle += 2.1;
    }
    return vec3(s, h);
}

float shape(vec2 p) {
    // A dolphin along the x axis, nose to the right.
    float x = p.x, bend = p.y - 0.34 * x * x;
    float w = 0.20 * sqrt(max(1.0 - x, 0.0)) * smoothstep(-1.1, 0.45, x);
    w = mix(w, 0.032, smoothstep(0.76, 0.90, x)) * step(-1.05, x);
    float d = max(abs(bend) - w, max(x - 1.10, -x - 1.05));
    vec2 f = vec2(x + 0.02, -bend - 0.13);
    d = min(d, max(max(f.x - 0.13 + f.y * 0.4, -f.x - f.y * 1.3 - 0.02), f.y - 0.20));      // back fin
    vec2 b = vec2(x - 0.32, bend - 0.12);
    d = min(d, max(max(b.x - 0.10 + b.y * 0.7, -b.x - 0.05 - b.y * 0.9), max(b.y - 0.22, -b.y - 0.08)));      // side fin
    vec2 k = vec2(x + 1.03, abs(bend));
    d = min(d, max(abs(k.x + k.y * 0.55) - 0.09 + k.y * 0.2, k.y - 0.27));                   // tail
    return d;
}

vec4 effect(vec2 uv) {
    float ratio = size.x / size.y, x = (uv.x - 0.5) * ratio;
    vec3 c;
    if (uv.y < H) {
        float y = H - uv.y;
        c = heaven(x, y);
        float d = length(vec2(x, y - 0.075));
        c = mix(c, sun * 1.15 + 0.1, 1.0 - smoothstep(0.066, 0.069, d));
        if (y > 0.25) c += step(0.9975, hash(floor(uv * size / 3.0) * 0.731 + floor(uv.yx * size.yx / 3.0) * 1.317)) * smoothstep(0.25, 0.55, y) * (0.5 + 0.5 * sin(time * 1.5 + uv.x * 900.0)) * 0.8;
        // Far away land.
        float land = y > 0.05 ? 0.0 : 0.035 * noise(vec2(x * 3.0 + 7.0, 1.0)) * smoothstep(0.35, 0.8, abs(x + 0.1)) + 0.012 * noise(vec2(x * 22.0, 4.0)) * smoothstep(0.4, 0.7, abs(x + 0.1));
        c = mix(c, sky * 0.55 + glow * 0.16, 1.0 - smoothstep(land - 0.001, land + 0.001, y));
    } else {
        float y = uv.y - H, far = 0.16 / (y + 0.012);
        vec2 p = vec2(x * far * 3.2, far * 6.0);
        vec3 s = swell(p);
        // Far away the waves are too small to see one by one.
        float calm = 1.0 / (1.0 + far * 0.22);
        vec2 slope = s.xy * 0.23 * waves * (0.7 + 0.6 * bass) * calm;
        float up = clamp(0.02 + y * 0.75 + slope.y * 0.24, 0.004, 0.6);
        vec3 mirror = heaven(x + slope.x * 0.22, up);
        float facing = pow(1.0 - clamp(0.10 + y * 0.95 + slope.y * 0.35, 0.0, 1.0), 3.0);
        vec3 deep = sky * 0.30 + vec3(0.0, 0.05, 0.08);
        c = mix(deep + vec3(0.0, 0.10, 0.11) * s.z * 0.35 * calm, mirror, clamp(0.18 + facing * 0.85, 0.0, 1.0));
        // The road of light under the sun.
        float road = exp(-pow(abs(x + slope.x * 0.30) / (0.035 + y * 0.32), 2.0));
        c += sun * road * smoothstep(0.10, 0.75, 0.5 + slope.y * 1.3 - slope.x * 0.4) * (0.75 + 0.5 * volume) * exp(-y * 1.5);
        if (s.z > 1.45 && y > 0.10) c += smoothstep(1.45, 1.95, s.z) * smoothstep(0.10, 0.4, y) * noise(p * 5.0) * 0.30 * waves;
        c = mix(c, glow * 0.8 + sky * 0.25, exp(-y * 70.0) * 0.7);
    }
    // A small sailing boat.
    vec2 b = vec2(x - 0.52 + 0.02 * sin(time * 0.05), uv.y - H - 0.012 - 0.0015 * sin(time * 0.9));
    float roll = 0.05 * sin(time * 0.7);
    b = mat2(cos(roll), sin(roll), -sin(roll), cos(roll)) * b / 0.062;
    float hull = max(abs(b.x) - 0.62 + b.y * 0.9, max(b.y - 0.17, -b.y - 0.02));
    float sail = max(max(b.x - 0.02, -b.y - 1.45), max(-b.x - (b.y + 1.45) * 0.42, b.y + 0.12));
    float jib = max(max(-b.x + 0.06, b.y + 0.12), b.x - (b.y + 1.25) * 0.40);
    float boat = min(hull, min(sail, jib));
    c = mix(c, sky * 0.22 + glow * 0.10 * step(sail, 0.0), 1.0 - smoothstep(0.0, 0.03, boat));

    // The dolphin: up and down along an arc that starts where it was clicked.
    float go = since / 1.7;
    if (go < 1.6) {
        float near = clamp((max(touch.y, H + 0.10) - H) / (1.0 - H), 0.15, 1.0), big = 0.08 + 0.13 * near;
        vec2 from = vec2((touch.x - 0.5) * ratio, max(touch.y, H + 0.10));
        vec2 at = from + vec2((go - 0.5) * 5.2 * big, -(1.0 - pow(2.0 * go - 1.0, 2.0)) * 2.0 * big + 0.25 * big);
        float a = atan((2.0 * go - 1.0) * 8.0, 5.2);
        vec2 q = vec2(x, uv.y) - at;
        q = mat2(cos(a), -sin(a), sin(a), cos(a)) * q / big;
        float wet = 1.0 - smoothstep(from.y - 0.004, from.y + 0.004, uv.y);
        float d = shape(q);
        vec3 skin = mix(sky * 0.35 + 0.02, glow * 0.55 + sky * 0.4, smoothstep(0.04, 0.17, q.y - 0.34 * q.x * q.x));
        skin += sun * 0.6 * smoothstep(0.03, 0.0, abs(d + 0.015)) * step(q.y, 0.0);
        c = mix(c, skin, (1.0 - smoothstep(-0.008, 0.012, d)) * wet * step(go, 1.0));
        // Splashes going out and coming in.
        for (int k = 0; k < 2; k++) {
            float s = go - float(k) * 0.93;
            if (s < 0.0 || s > 0.62) continue;
            vec2 o = from + vec2((float(k) - 0.5) * 4.7 * big, 0.0);
            for (int i = 0; i < 14; i++) {
                float n = float(i), v = hash(vec2(n, float(k)));
                vec2 drop = o + big * vec2((v - 0.5) * 4.2 * s, -(1.0 + 1.6 * hash(vec2(n, 9.0))) * s * 2.6 + 6.5 * s * s);
                c += (sun * 0.5 + 0.4) * (1.0 - smoothstep(0.3, 1.0, length(vec2(x, uv.y) - drop) / (big * (0.09 - 0.08 * s)))) * (1.0 - s * 1.5) * wet;
            }
            vec2 r = (vec2(x, uv.y) - o) * vec2(1.0, 3.6);
            c += sun * 0.35 * exp(-abs(length(r) - s * big * 3.6) * 60.0) * (1.0 - s * 1.6) * step(H, uv.y);
        }
    }
    // Seagulls.
    if (abs(uv.y - 0.252) < 0.085) for (int i = 0; i < 4; i++) {
        float n = float(i);
        vec2 g = vec2(x, uv.y) - vec2(mod(time * 0.013 + n * 0.09 + 0.3, 2.4) - 1.2, 0.20 + 0.035 * n + 0.012 * sin(time * 0.3 + n * 2.0));
        g /= 0.017 - 0.002 * n;
        float flap = 0.35 + 0.35 * sin(time * (2.2 + n * 0.3) + n * 2.0);
        float wing = abs(g.y + flap * abs(g.x) * (1.6 - abs(g.x)) - 0.1) - 0.13 * (1.0 - abs(g.x));
        c = mix(c, sky * 0.4, (1.0 - smoothstep(0.0, 0.09, wing)) * step(abs(g.x), 1.0));
    }
    return vec4(c, 1.0);
}
