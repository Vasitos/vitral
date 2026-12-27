// A few shooting stars per click, and a single one now and then.
uniform vec3 color; // color = 0.85 1.00 0.95 Color

float random(float n) { return fract(sin(n * 91.17) * 43758.5453); }
float streak(vec2 p, float t, float n) {
    if (t < 0.0 || t > 1.4) return 0.0;
    vec2 a = vec2(0.45 + 1.0 * random(n), 0.03 + 0.12 * random(n + 4.0));
    vec2 dir = normalize(vec2(random(n + 9.0) > 0.5 ? 1.0 : -1.0, 0.34));
    vec2 d = p - a - dir * t * 0.62;
    float behind = -dot(d, dir), side = abs(d.x * dir.y - d.y * dir.x);
    float tail = step(0.0, behind) * smoothstep(0.30, 0.0, behind) * smoothstep(0.0028 * (1.0 - behind * 3.0), 0.0, side);
    return (tail + 0.0000135 / (dot(d, d) + 0.000012)) * smoothstep(1.4, 0.7, t);
}
vec4 effect(vec2 uv) {
    if (uv.y > 0.6 || (since > 3.0 && abs(mod(time, 17.0) - 3.7) > 0.71)) return vec4(0);
    vec2 p = vec2(uv.x * size.x / size.y, uv.y);
    float every = 17.0, n = floor(time / every);
    float click = floor(time - since + 0.5);
    float light = streak(p, mod(time, every) - 3.0, n) + (since < 3.0 ? streak(p, since, click) + streak(p, since - 0.35, click + 31.0) + streak(p, since - 0.6, click + 57.0) : 0.0);
    return vec4(color, light * smoothstep(0.60, 0.40, uv.y));
}
