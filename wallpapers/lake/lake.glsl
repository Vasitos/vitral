uniform vec3 color1; // color = 0.18 0.95 0.62 Aurora, bottom
uniform vec3 color2; // color = 0.52 0.28 1.00 Aurora, top
uniform vec3 sky;    // color = 0.03 0.06 0.17 Sky
uniform float speed; // 0..3 = 1 Speed

const float SHORE = 0.655;
float random(float n) { return fract(sin(n * 91.17) * 43758.5453); }
float random2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float soft(float x) { float i = floor(x), f = fract(x); return mix(random(i), random(floor(i + 1.5)), f * f * (3.0 - 2.0 * f)); }
float soft2(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(random2(i), random2(floor(i + vec2(1.5, 0.5))), f.x), mix(random2(floor(i + vec2(0.5, 1.5))), random2(floor(i + 1.5)), f.x), f.y);
}
// Mountain range with peaks: straight lines between random heights, finer and finer.
float ridge(float x) {
    float h = 0.0, a = 0.55;
    for (int i = 0; i < 6; i++) { float k = floor(x); h += a * mix(random(k), random(floor(k + 1.5)), fract(x)); x = x * 2.07 + 3.1; a *= 0.48; }
    return h;
}
// A row of pines.
float pines(vec2 p, float gap, float tall, float seed) {
    if (p.y < 0.0 || p.y > tall) return 0.0;
    float d = 0.0;
    for (int k = -1; k <= 1; k++) {
        float i = floor(floor(p.x / gap) + float(k) + 0.5), r = random(i + seed);
        float h = tall * (0.45 + 0.55 * r), y = p.y / h;
        float branches = 0.62 + 0.38 * fract(y * (6.0 + 3.0 * r));
        float wide = h * 0.21 * (1.0 - y) * branches;
        d = max(d, step(0.0, y) * step(y, 1.0) * smoothstep(0.0012, -0.0004, abs(p.x - (i + 0.2 + 0.6 * random(i * 3.0 + seed)) * gap) - wide));
    }
    return d;
}

vec3 heaven(vec2 p) {
    float t = time * speed * 0.10;
    vec3 c = sky * (0.45 + 1.7 * p.y);
    vec2 e = floor(p * 95.0); vec2 spot = fract(p * 95.0) - 0.25 - 0.5 * vec2(random2(e + 3.0), random2(e + 7.0));
    float r = random2(e);
    if (r > 0.90) c += vec3(0.85, 0.92, 1.0) * smoothstep(0.02 + 0.13 * (r - 0.9) * 10.0, 0.0, length(spot)) * (0.6 + 0.4 * sin(time * (1.0 + 20.0 * (r - 0.9)) + r * 900.0) + treble);
    vec3 light = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        float n = float(i);
        float x = p.x * (1.15 + n * 0.45) + n * 7.3 + t * (0.7 + n * 0.25);
        float foot = 0.43 + 0.22 * (soft(x) - 0.5) + 0.05 * sin(x * 2.3 + t * 3.0) + n * 0.022;
        float d = foot - p.y;
        if (d < -0.055) continue;
        float curtain = smoothstep(-0.055, 0.045, d) * exp(-max(d, 0.0) * (7.5 - 2.5 * bass));
        float strands = 0.45 + 0.55 * soft(p.x * 42.0 + n * 40.0 + t * 9.0 + 7.0 * soft(x * 3.0));
        light += mix(color1, color2, clamp(d * 3.4 + n * 0.08, 0.0, 1.0)) * curtain * strands * (0.34 + 0.13 * volume);
    }
    return c + light;
}
vec3 mountains(vec2 p, float top, float bright) {
    float slope = ridge(p.x * 3.3 + 2.03) - ridge(p.x * 3.3 + 1.97);
    float rock = soft2(vec2(p.x * 60.0 + (p.y - top) * 70.0 * sign(slope), p.y * 26.0)) * 0.6 + soft2(p * 130.0) * 0.4;
    float snow = smoothstep(0.02, -0.02, p.y - top - 0.055 - 0.075 * rock);
    vec3 stone = sky * (0.75 + 0.35 * rock);
    vec3 c = mix(stone, mix(sky * 2.6, color1 * 0.55 + sky * 2.4, clamp(0.5 + slope * 9.0, 0.0, 1.0) * bright), snow * (0.55 + 0.45 * rock));
    return mix(c, sky * 1.5 + color1 * 0.10 * bright, smoothstep(top, SHORE, p.y) * 0.75);
}

vec3 scene(vec2 p) {
    float bright = 0.55 + 0.6 * volume;
    // Distant mountains with snow. What they hide is not worked out.
    float top = p.y < 0.28 ? 1.0 : SHORE - 0.05 - 0.30 * ridge(p.x * 3.3 + 2.0) * (0.55 + 0.45 * smoothstep(0.35, 1.5, abs(p.x - 0.75) * 2.0));
    vec3 c = p.y > top ? mountains(p, top, bright) : heaven(p);
    float tree = pines(vec2(p.x, SHORE - p.y), 0.017, 0.055, 3.0);
    c = mix(c, sky * 0.55, max(tree, step(SHORE - 0.010, p.y)));
    return c;
}

vec4 effect(vec2 uv) {
    vec2 p = vec2(uv.x * size.x / size.y, uv.y);
    // Large pines at the sides, which frame without covering the center.
    float side = abs(uv.x - 0.5) * 2.0;
    float ground = 1.03 - 0.16 * smoothstep(0.45, 1.0, side) + 0.012 * soft(p.x * 9.0);
    if (p.y >= ground) return vec4(sky * 0.16, 1.0);
    vec3 c;
    if (p.y < SHORE) c = scene(p);
    else {
        float h = p.y - SHORE;
        float wave = soft2(vec2(p.x * 7.0 + time * 0.12, h * 70.0 / (0.25 + 3.0 * h) - time * 0.5)) - 0.5;
        c = scene(vec2(p.x + wave * 0.055 * h * (1.0 + 2.0 * bass), SHORE - h * 1.55 - wave * 0.05 * smoothstep(0.0, 0.1, h)));
        c = c * (0.80 - 0.9 * h) + sky * 0.25 + color1 * 0.10 * exp(-h * 90.0);
    }
    float border = pines(vec2(p.x, ground + 0.01 - p.y), 0.072, 0.52 * smoothstep(0.50, 0.98, side) + 0.02, 11.0);
    c = mix(c, sky * 0.16, border);
    return vec4(c, 1.0);
}
