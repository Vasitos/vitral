uniform vec3 color;    // color = 0.85 0.90 1.00 Color
uniform vec3 sky;      // color = 0.02 0.02 0.07 Sky color
uniform float opacity; // 0..1 = 1 Sky opacity
uniform float amount;  // 0..1 = 0.5 Amount
uniform float drift;   // 0..5 = 0.6 Movement

vec3 random(vec2 p) {
    vec3 q = vec3(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)), dot(p, vec2(419.2, 371.9)));
    return fract(sin(q) * 43758.5453);
}

vec4 effect(vec2 uv) {
    float light = 0.0;
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        vec2 p = uv * size / (52.0 + 34.0 * n) + vec2(time * drift * 0.05 * (n + 1.0), n * 31.0);
        vec2 cell = floor(p);
        vec3 r = random(cell);
        if (r.z > amount * 0.75) continue;
        float twinkle = 0.55 + 0.45 * sin(time * (1.0 + r.x * 3.0) + r.y * 40.0) + treble * r.y;
        float d = length(fract(p) - 0.2 - 0.6 * r.xy);
        light += twinkle * smoothstep(0.045 + 0.03 * r.x, 0.0, d) + twinkle * 0.12 * smoothstep(0.2, 0.0, d);
    }
    light = clamp(light, 0.0, 1.0);
    float total = max(light, opacity);
    return vec4((sky * (0.7 + uv.y) * opacity * (1.0 - light) + color * light) / max(total, 0.001), total);
}
