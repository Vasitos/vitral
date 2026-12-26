// Signs that rain down a screen, made up on the spot. Click to send a wave through them.
uniform vec3 tint;     // color = 0.20 1.0 0.45 Color
uniform float speed;   // 0..3 = 1 Speed
uniform float columns; // 40..160 = 96 Columns

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }

// A made-up sign: 5 by 7 dots, the same on both sides half of the time.
float glyph(vec2 f, float id) {
    vec2 g = vec2(f.x * 7.0 - 1.0, f.y * 9.0 - 1.0), k = floor(g);
    if (k.x < 0.0 || k.x > 4.0 || k.y < 0.0 || k.y > 6.0) return 0.0;
    float x = fract(id * 7.7) > 0.5 ? abs(k.x - 2.0) : k.x;
    float on = step(0.52, hash(vec2(x + id * 13.0, k.y + id * 3.0)));
    vec2 d = abs(fract(g) - 0.5);
    return on * (1.0 - smoothstep(0.38, 0.52, max(d.x, d.y)));
}

vec3 layer(vec2 uv, float n, float seed) {
    vec2 grid = vec2(n, floor(n * size.y / size.x * 0.72)), g = uv * grid, id = floor(g);
    float h = hash(vec2(id.x, seed)), pace = (0.25 + 0.75 * hash(vec2(id.x, seed + 1.0))) * speed * (0.8 + 0.7 * bands[int(mod(id.x, 16.0))]);
    float len = 0.35 + 0.65 * hash(vec2(id.x, seed + 2.0));
    float y = id.y / grid.y, head = fract(time * 0.16 * (0.4 + h) * speed + h * 7.0) * (1.0 + len);
    float tail = (head - y) / len;
    float lit = step(0.0, tail) * pow(clamp(1.0 - tail, 0.0, 1.0), 1.6);
    float first = step(0.0, head - y) * step(head - y, 1.0 / grid.y);
    // Each sign changes from time to time, and near the head all the time.
    float swap = floor(time * (0.4 + 5.0 * step(tail, 0.08) + 2.0 * step(0.93, hash(id + seed))) + hash(id) * 9.0);
    float s = glyph(fract(g), hash(id + swap * 0.37 + seed));
    vec2 away = (uv - touch) * vec2(size.x / size.y, 1.0);
    float wave = exp(-abs(length(away) - since * 0.7) * 14.0) * exp(-since * 0.9) * step(since, 6.0);
    lit = max(lit * (0.72 + 0.45 * pace), wave);
    return (mix(tint, vec3(1.0), max(first * 0.85, wave * 0.6)) * (lit + first)) * s + tint * lit * 0.055;
}

vec4 effect(vec2 uv) {
    vec3 c = tint * 0.018;
    c += layer(uv + 0.01 * (mouse - 0.5), floor(columns), 1.0);
    c += layer(uv * 0.98 + 0.03 * (mouse - 0.5) + 0.01, floor(columns * 1.7), 4.0) * 0.22;
    c += tint * 0.05 * beat;
    vec2 p = uv - 0.5;
    return vec4(c * (1.12 - 1.3 * dot(p, p)), 1.0);
}
