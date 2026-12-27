// An astronaut adrift over a planet. Click and they wave at you.
uniform vec3 planet;   // color = 0.16 0.42 0.72 Planet
uniform vec3 air;      // color = 0.42 0.80 1.0 Atmosphere
uniform vec3 nebula;   // color = 0.45 0.20 0.62 Nebula

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(floor(i + vec2(1.5, 0.5))), f.x), mix(hash(floor(i + vec2(0.5, 1.5))), hash(floor(i + vec2(1.5, 1.5))), f.x), f.y);
}
float cloud(vec2 p) {
    float v = 0.0, a = 0.5;
    for (int i = 0; i < 5; i++) { v += a * noise(p); p = mat2(0.8, 0.6, -0.6, 0.8) * p * 2.05 + 3.1; a *= 0.5; }
    return v;
}
mat2 turn(float a) { return mat2(cos(a), sin(a), -sin(a), cos(a)); }
float cover(float d) { return 1.0 - smoothstep(-0.006, 0.006, d); }
float box(vec2 p, vec2 h, float r) { vec2 d = abs(p) - h + r; return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r; }

// Paints a part with volume: light from the top left, the planet's glow from below.
void part(inout vec4 c, float d, vec3 tone) {
    float inside = clamp(-d / 0.11, 0.0, 1.0);
    vec3 s = tone * (0.62 + 0.38 * inside) + air * 0.20 * (1.0 - inside);
    s *= 1.0 - 0.45 * smoothstep(-0.018, 0.0, d);
    float a = cover(d);
    c = vec4(mix(c.rgb, s, a), max(c.a, a));
}
float limb(vec2 p, vec2 a, vec2 b, vec2 e, float r) {
    vec2 q = p - a, d = b - a; float x = length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0));
    q = p - b; d = e - b;
    return min(x, length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0))) - r;
}

vec3 stars(vec2 p) {
    vec3 c = vec3(0);
    for (int i = 0; i < 3; i++) {
        vec2 g = p * (26.0 + 22.0 * float(i)), id = floor(g);
        float h = hash(id + float(i) * 9.0);
        vec2 q = fract(g) - 0.5 - (vec2(hash(id + 3.0), hash(id + 5.0)) - 0.5) * 0.7;
        float on = step(0.80, h) * (0.6 + 0.4 * sin(time * (0.6 + h) + h * 90.0));
        c += mix(vec3(0.7, 0.8, 1.0), vec3(1.0, 0.85, 0.7), hash(id + 7.0)) * on * exp(-length(q) * (22.0 - 3.0 * float(i))) * 1.6;
    }
    return c;
}

vec4 effect(vec2 uv) {
    float ratio = size.x / size.y;
    vec2 p = (uv - 0.5) * vec2(ratio, 1.0), look = (mouse - 0.5) * 0.02;
    vec3 c = vec3(0.012, 0.014, 0.035);
    vec2 o = p - vec2(0.38, 1.22) + look * 2.0;
    float R = 1.02, d = length(o) - R;
    // Behind the planet there is nothing to work out.
    if (d > -0.003) {
    float n = cloud(p * 2.1 + 5.0 + look), m = cloud(p * 3.4 - 2.0 + n);
    c += nebula * pow(n, 2.2) * 0.9 + air * 0.35 * pow(m, 4.0) + nebula.zxy * 0.25 * pow(m * n, 2.0);
    c += stars(p + look);
    }

    // The planet turns below.
    c += air * (0.55 * exp(-max(d, 0.0) * 16.0) + 0.20 * exp(-max(d, 0.0) * 4.5)) * (1.0 + 0.4 * bass) * smoothstep(-1.1, 0.4, -o.y - o.x * 0.5 + 0.2);
    if (d < 0.004) {
        vec3 s = vec3(o / R, sqrt(max(1.0 - dot(o, o) / (R * R), 0.0)));
        vec2 q = vec2(atan(-s.y, s.z) + time * 0.006, s.x * 1.4);
        float land = cloud(q * 3.6 + 2.0), k = cloud(vec2(q.x * 5.0 + time * 0.004, q.y * 8.0) + land);
        vec3 g = mix(planet * 0.7, planet * 1.1, noise(q * 9.0));
        g = mix(g, mix(vec3(0.22, 0.42, 0.24), vec3(0.62, 0.52, 0.34), noise(q * 12.0)), smoothstep(0.50, 0.56, land));
        g = mix(g, vec3(1.0), smoothstep(0.50, 0.75, k) * 0.85);
        float lit = clamp(dot(s, normalize(vec3(-0.65, -0.72, 0.30))) * 1.5 + 0.10, 0.0, 1.0);
        g = g * lit + air * pow(1.0 - s.z, 3.0) * 0.9 * (0.25 + lit);
        // Cities on the night side.
        g += vec3(1.0, 0.72, 0.35) * step(0.93, hash(floor(q * 130.0))) * smoothstep(0.52, 0.60, land) * (1.0 - smoothstep(0.0, 0.22, lit)) * (0.7 + 0.6 * volume);
        c = mix(c, g, 1.0 - smoothstep(-0.003, 0.003, d));
    }
    // A small moon.
    vec2 l = p - vec2(-0.62, -0.28) + look * 0.5;
    float ld = length(l) - 0.055;
    if (ld < 0.001) {
    vec3 gray = vec3(0.72, 0.70, 0.76) * (0.75 + 0.35 * noise(l * 60.0)) * clamp(dot(vec3(l / 0.055, sqrt(max(1.0 - dot(l, l) / 0.003025, 0.0))), normalize(vec3(-0.6, -0.5, 0.5))) * 1.3, 0.03, 1.0);
    c = mix(c, gray, 1.0 - smoothstep(-0.001, 0.001, ld));
    }

    // The astronaut drifts and turns slowly.
    vec2 at = vec2(-0.12 + 0.05 * sin(time * 0.17), -0.055 + 0.035 * sin(time * 0.23 + 1.0)) - look * 3.0;
    float a = 0.26 * sin(time * 0.13) - 0.16;
    vec2 q = turn(-a) * (p - at) / 0.205;
    // The cord that ties them to the ship, out of the picture.
    float s = clamp((p.x + 0.95) / (at.x + 0.95), 0.0, 1.0);
    float rope = mix(-0.62, at.y + 0.02, s) + 0.10 * sin(s * 6.5 + time * 0.35) * (1.0 - s) * s * 3.0;
    c = mix(c, vec3(0.85, 0.80, 0.72) * (0.35 + 0.65 * s), (1.0 - smoothstep(0.0012, 0.0032, abs(p.y - rope) / (1.0 + 0.8 * abs(sin(s * 7.0))))) * step(p.x, at.x));
    if (dot(q, q) < 6.0) {
        vec3 suit = vec3(0.93, 0.94, 0.97), dark = vec3(0.34, 0.37, 0.46), trim = vec3(0.96, 0.45, 0.20);
        float w = time * 0.5, hi = smoothstep(0.0, 0.6, since) * (1.0 - smoothstep(3.6, 4.4, since));
        vec4 man = vec4(0);
        part(man, box(q - vec2(0.0, 0.10), vec2(0.40, 0.42), 0.12), dark);                                   // backpack
        vec2 k1 = vec2(-0.24, 0.90 + 0.03 * sin(w)), k2 = vec2(0.26, 0.86 - 0.03 * sin(w * 1.1));
        vec2 f1 = k1 + vec2(-0.10 + 0.05 * sin(w * 0.9), 0.36), f2 = k2 + vec2(0.17 + 0.05 * sin(w * 0.8), 0.31);
        part(man, limb(q, vec2(-0.15, 0.48), k1, f1, 0.145), suit);
        part(man, limb(q, vec2(0.15, 0.48), k2, f2, 0.145), suit);
        part(man, box(turn(-0.15) * (q - f1 - vec2(-0.03, 0.10)), vec2(0.20, 0.11), 0.08), dark);
        part(man, box(turn(0.30) * (q - f2 - vec2(0.06, 0.08)), vec2(0.20, 0.11), 0.08), dark);
        part(man, box(q - vec2(0.0, 0.22), vec2(0.315, 0.40), 0.17), suit);                                  // body
        vec2 e1 = vec2(-0.56, 0.24 + 0.04 * sin(w * 1.2)), h1 = e1 + vec2(-0.16, 0.24 + 0.03 * sin(w));
        vec2 e2 = mix(vec2(0.58, 0.18 - 0.04 * sin(w)), vec2(0.60, -0.10), hi), h2 = mix(e2 + vec2(0.24, 0.14), e2 + vec2(0.10 + 0.17 * sin(since * 8.0), -0.38), hi);
        part(man, limb(q, vec2(-0.28, 0.00), e1, h1, 0.118), suit);
        part(man, limb(q, vec2(0.28, 0.00), e2, h2, 0.118), suit);
        part(man, length(q - h1 - vec2(-0.02, 0.05)) - 0.125, trim);
        part(man, length(q - h2 - vec2(0.02, mix(0.03, -0.05, hi))) - 0.125, trim);
        part(man, box(q - vec2(0.0, 0.25), vec2(0.17, 0.115), 0.03), vec3(0.55, 0.60, 0.70));                // chest controls
        for (int i = 0; i < 4; i++) {
            float x = float(i), b = bands[i * 4];
            float dd = box(q - vec2(-0.105 + 0.07 * x, 0.30 - 0.05 * b), vec2(0.022, 0.015 + 0.05 * b), 0.004);
            man.rgb = mix(man.rgb, mix(vec3(0.3, 1.0, 0.6), vec3(1.0, 0.4, 0.3), x / 3.0), cover(dd));
        }
        man.rgb = mix(man.rgb, trim, cover(max(abs(q.y - 0.555) - 0.022, abs(q.x) - 0.30)));
        part(man, length((q - vec2(0.0, -0.36)) * vec2(0.96, 1.0)) - 0.40, suit);                            // helmet
        vec2 g = q - vec2(0.02, -0.35);
        float visor = length(g * vec2(0.86, 1.06)) - 0.285;
        man.rgb = mix(man.rgb, vec3(0.45, 0.48, 0.58), cover(visor - 0.03));
        // What they see: the planet, the stars, and you.
        vec3 r = mix(vec3(0.03, 0.03, 0.09) + nebula * 0.35 * noise(g * 5.0 + time * 0.03), planet * 1.1 + air * 0.35, smoothstep(0.02, 0.07, g.y + 0.35 * g.x * g.x - 0.05));
        r += air * 0.8 * exp(-abs(g.y + 0.35 * g.x * g.x - 0.045) * 40.0) + step(0.97, hash(floor(g * 34.0))) * step(g.y, 0.0) * 0.8;
        r += vec3(1.0, 0.75, 0.35) * 0.30 * smoothstep(0.30, 0.0, length(g - vec2(0.10, 0.18)));
        r += 0.75 * cover(max(abs(length(g - vec2(0.03, 0.02)) - 0.225) - 0.014, max(g.x + 0.05, g.y + 0.02))) + 0.6 * cover(length(g - vec2(-0.115, -0.175)) - 0.022);
        man.rgb = mix(man.rgb, r, cover(visor));
        part(man, box(q - vec2(-0.395, -0.35), vec2(0.045, 0.12), 0.03), trim);
        part(man, box(q - vec2(0.395, -0.35), vec2(0.045, 0.12), 0.03), trim);
        man.rgb *= 0.80 + 0.35 * smoothstep(0.9, -0.9, q.x + q.y * 0.6);
        c = mix(c, man.rgb, man.a);
    }
    return vec4(c, 1.0);
}
