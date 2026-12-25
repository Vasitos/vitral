uniform vec3 color;   // color = 1.00 1.00 1.00 Color
uniform float amount; // 0..1 = 0.5 Amount
uniform float speed;  // 0..3 = 0.7 Speed
uniform float flake;  // 0.4..2.5 = 1 Size
uniform float wind;   // -2..2 = 0.3 Wind

vec2 random(vec2 p) { return fract(sin(vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)))) * 43758.5453); }

vec4 effect(vec2 uv) {
    vec2 p = uv * size / 1080.0;
    float light = 0.0;
    for (int i = 0; i < 6; i++) {
        float n = float(i), zoom = 4.0 + n * 2.6;
        vec2 q = p * zoom;
        q.y -= time * speed * (0.75 + 0.1 * n);
        q.x -= time * wind * 0.45 + n * 5.7;
        // Each column has its own height, so no rows form.
        q.y += random(vec2(floor(q.x), n)).x * 40.0;
        vec2 cell = floor(q), r = random(cell + n * 17.0);
        if (r.x * 0.9 > amount) continue;
        vec2 at = 0.28 + 0.44 * r.yx + vec2(0.16 * sin(time * (0.6 + r.y) + r.x * 30.0), 0.0);
        float radius = flake * (0.045 + 0.05 * r.y);
        light += smoothstep(radius, radius * 0.25, length(fract(q) - at)) * (0.95 - n * 0.11);
    }
    return vec4(color, light * (0.85 + 0.3 * volume));
}
