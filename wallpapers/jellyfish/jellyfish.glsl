uniform vec3 water;  // color = 0.02 0.16 0.34 Water
uniform vec3 color1; // color = 0.35 0.85 1.00 Jellyfish, one color
uniform vec3 color2; // color = 1.00 0.42 0.85 Jellyfish, another color
uniform float speed; // 0..3 = 1 Speed

float random(float n) { return fract(sin(n * 91.17) * 43758.5453); }
float random2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float soft(float x) { float i = floor(x), f = fract(x); return mix(random(i), random(floor(i + 1.5)), f * f * (3.0 - 2.0 * f)); }

// `p` in jellyfish radii; returns its light without color and how much it covers.
vec2 jelly(vec2 p, float n, float t, float strength) {
    // It closes fast and opens slowly.
    float phase = fract(t * 0.42 + random(n)), squeeze = smoothstep(0.0, 0.18, phase) * smoothstep(1.0, 0.18, phase);
    float wide = 1.0 - 0.20 * squeeze, tall = 0.82 + 0.16 * squeeze;
    vec2 b = vec2(p.x / wide, p.y / tall);
    float r = length(b), light = 0.0, body = 0.0;
    float skirt = 0.16 + 0.05 * sin(b.x * 16.0 + t * 1.5);
    if (b.y < skirt && r < 1.0) {
        float inside = smoothstep(1.0, 0.97, r);
        float veins = pow(0.5 + 0.5 * cos(atan(b.x, -b.y + 0.35) * 18.0), 5.0) * smoothstep(0.25, 0.9, r);
        light += inside * (0.13 + 0.75 * pow(r, 7.0) + 0.25 * veins + 0.50 * smoothstep(0.10, 0.0, skirt - b.y));
        // The organs, which glow with their band.
        for (int k = 0; k < 4; k++) light += inside * (0.45 + 1.1 * strength) * smoothstep(0.17, 0.10, length(b - vec2((float(k) - 1.5) * 0.27, -0.36 + 0.09 * abs(float(k) - 1.5))));
        body = inside * 0.72;
    }
    if (p.y > 0.0 && p.y < 5.2 && abs(p.x) < 1.6) {
        // Thin tentacles outside and frilly arms in the middle.
        for (int k = 0; k < 9; k++) {
            float u = (float(k) - 4.0) / 4.0, s = random(n * 7.0 + float(k));
            float reach = 2.6 + 2.4 * s;
            if (p.y > reach) continue;
            float x = u * wide * 0.86 * (1.0 - 0.07 * p.y) + 0.17 * p.y * sin(p.y * (1.1 + 0.5 * s) - t * 1.3 + s * 6.0) * 0.55;
            light += 0.42 * smoothstep(0.030, 0.0, abs(p.x - x)) * smoothstep(reach, 0.0, p.y) * smoothstep(0.02, 0.16, p.y);
        }
        if (p.y < 3.0 && abs(p.x) < 0.5) for (int k = 0; k < 3; k++) {
            float u = float(k) - 1.0;
            float x = u * 0.20 + 0.13 * sin(p.y * 1.7 - t * 1.6 + u * 2.0) * min(p.y, 1.6);
            float g = (0.10 + 0.045 * sin(p.y * 17.0 - t * 2.0 + u * 3.0)) * smoothstep(3.2, 0.3, p.y);
            light += 0.36 * smoothstep(g, g * 0.25, abs(p.x - x)) * smoothstep(3.0, 0.0, p.y);
        }
    }
    return vec2(light + 0.16 * exp(-max(r - 0.6, 0.0) * 2.1) * (0.6 + strength), body);
}

vec4 effect(vec2 uv) {
    float wide = size.x / size.y, t = time * speed;
    vec2 p = vec2(uv.x * wide, uv.y);
    vec3 c = mix(water * 1.9 + vec3(0.0, 0.07, 0.09), water * 0.22, smoothstep(-0.1, 0.95, uv.y));
    // Sun rays from above.
    if (uv.y < 0.85) {
    float a = (p.x - wide * 0.62) / (uv.y + 0.55);
    float rays = soft(a * 9.0 + t * 0.10) * soft(a * 21.0 - t * 0.16);
    c += vec3(0.25, 0.65, 0.75) * rays * smoothstep(0.85, 0.0, uv.y) * (0.42 + 0.3 * volume);
    }
    // Plankton.
    for (int i = 0; i < 2; i++) {
        vec2 q = p * (24.0 + 17.0 * float(i)) + vec2(sin(t * 0.15) * 2.0, t * (0.25 + 0.2 * float(i))), id = floor(q);
        float s = random2(id);
        if (s > 0.70) c += color1 * 0.42 * smoothstep(0.02 + 0.22 * (s - 0.70), 0.0, length(fract(q) - 0.25 - 0.5 * vec2(random2(id + 2.0), random2(id + 5.0)))) * (0.5 + 0.5 * sin(t + s * 90.0) + treble);
    }
    float startle = exp(-since * 0.9);
    // From the farthest to the nearest.
    for (int i = 0; i < 9; i++) {
        float n = float(i), near = n / 8.0;
        float radius = mix(0.030, 0.118, near * near * 0.6 + near * 0.4);
        float rise = fract(0.30 + n * 0.381 + t * (0.0045 + 0.0035 * random(n)));
        vec2 center = vec2(wide * (0.09 + 0.82 * fract(n * 0.618 + 0.12)) + 0.05 * sin(t * 0.13 + n * 2.0), 1.16 - 1.62 * rise);
        float tilt = 0.22 * sin(t * 0.17 + n * 1.7);
        vec2 q = mat2(cos(tilt), -sin(tilt), sin(tilt), cos(tilt)) * (p - center) / radius;
        if (abs(q.x) > 3.2 || q.y < -3.0 || q.y > 5.4) continue;
        float strength = bands[int(mod(n * 2.0 + 1.0, 14.0))] + 1.3 * startle;
        vec2 m = jelly(q, n, t * (1.0 + 0.3 * startle), strength);
        vec3 tone = mix(color1, color2, smoothstep(0.25, 0.75, random(n + 11.0)));
        c = c * (1.0 - m.y * 0.45) + tone * m.x * mix(0.30, 0.92, near) * (0.8 + 0.6 * strength);
    }
    // Sea floor with seaweed. Nothing grows above this.
    if (uv.y < 0.70) return vec4(c, 1.0);
    float ground = 0.955 - 0.05 * soft(p.x * 2.3) - 0.018 * soft(p.x * 9.0);
    for (int k = -1; k <= 1; k++) {
        float i = floor(floor(p.x / 0.030) + float(k) + 0.5), r = random(i);
        float h = 0.05 + 0.15 * r * r, y = (ground + 0.02 - uv.y) / h;
        if (y < 0.0 || y > 1.0 || r < 0.35) continue;
        float x = (i + 0.5) * 0.030 + 0.020 * y * sin(t * 0.8 + i + y * 3.0);
        float leaf = smoothstep(0.0045 * (1.0 - y * 0.8), 0.0015 * (1.0 - y), abs(p.x - x));
        c = mix(c, water * 0.16 + mix(color1, color2, r) * smoothstep(0.70, 1.0, y) * (0.35 + bands[int(r * 12.0)]), leaf);
    }
    c = mix(c, water * 0.10, smoothstep(ground, ground + 0.004, uv.y));
    return vec4(c, 1.0);
}
