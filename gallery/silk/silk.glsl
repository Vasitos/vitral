// Folds of light that never repeat. They lean towards the mouse and breathe with the music.
uniform vec3 one;      // color = 0.10 0.05 0.32 Color 1
uniform vec3 two;      // color = 0.85 0.16 0.52 Color 2
uniform vec3 three;    // color = 1.0 0.62 0.30 Color 3
uniform vec3 four;     // color = 0.12 0.62 0.85 Color 4
uniform float speed;   // 0..3 = 1 Speed
uniform float folds;   // 0.5..3 = 1.7 Folds

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }

float field(vec2 p, float t) {
    float v = 0.0;
    vec2 q = p;
    for (int i = 0; i < 4; i++) {
        float n = float(i);
        q += 0.62 / (n + 1.0) * vec2(sin(q.y * (1.5 + n * 0.55) + t * (0.31 + 0.07 * n) + n), cos(q.x * (1.3 + n * 0.62) - t * (0.27 + 0.05 * n) + n * 2.0));
        v += sin(q.x * 1.3 + q.y * 0.9 + n) / (n + 1.6);
    }
    return v;
}

vec4 effect(vec2 uv) {
    float t = time * speed * 0.55;
    vec2 p = (uv - 0.5) * vec2(size.x / size.y, 1.0) * 2.2 * folds;
    vec2 m = (mouse - 0.5) * vec2(size.x / size.y, 1.0) * 2.2 * folds, away = p - m;
    p += away * 0.35 * exp(-dot(away, away) * 1.3);
    vec2 hit = p - (touch - 0.5) * vec2(size.x / size.y, 1.0) * 2.2 * folds;
    p += normalize(hit + 1e-4) * 0.30 * sin(length(hit) * 6.0 - since * 5.0) * exp(-length(hit) * 0.9 - since * 0.9);
    float e = 0.012, v = field(p, t);
    vec2 slope = vec2(field(p + vec2(e, 0), t) - v, field(p + vec2(0, e), t) - v) / e;
    vec3 n = normalize(vec3(-slope * (0.55 + 0.25 * bass), 1.0));
    float k = 0.5 + 0.5 * sin(v * 1.9 + t * 0.2), l = 0.5 + 0.5 * sin(v * 1.3 + p.x * 0.7 - t * 0.17);
    vec3 c = mix(mix(one, two, smoothstep(0.1, 0.9, k)), mix(four, three, smoothstep(0.2, 0.9, k)), smoothstep(0.35, 0.95, l));
    float lit = clamp(dot(n, normalize(vec3(-0.5, -0.65, 0.65))), 0.0, 1.0);
    float shine = pow(clamp(dot(reflect(vec3(0, 0, -1), n), normalize(vec3(-0.35, -0.55, 0.85))), 0.0, 1.0), 22.0);
    c = c * (0.28 + 0.95 * lit) + mix(three, vec3(1.0), 0.6) * shine * (0.35 + 0.35 * volume);
    c += (hash(uv * size) - 0.5) / 160.0;
    vec2 o = uv - 0.5;
    return vec4(c * (1.08 - 0.7 * dot(o, o)), 1.0);
}
