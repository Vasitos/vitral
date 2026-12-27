uniform vec3 color;    // color = 0.75 0.80 0.92 Color
uniform float density; // 0..1 = 0.55 Density
uniform float speed;   // 0..4 = 1 Speed
uniform float height;  // 0..1 = 0.35 Starting height

float random(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(random(i), random(floor(i + vec2(1.5, 0.5))), f.x), mix(random(floor(i + vec2(0.5, 1.5))), random(floor(i + vec2(1.5, 1.5))), f.x), f.y);
}

vec4 effect(vec2 uv) {
    vec2 p = vec2(uv.x * size.x / size.y, uv.y) * 2.6;
    float t = time * speed * 0.06, n = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) {
        n += a * noise(p + vec2(t * float(i + 1), t * 0.3));
        p *= 2.0;
        a *= 0.5;
    }
    return vec4(color, smoothstep(0.25, 0.8, n) * density * smoothstep(height - 0.25, height + 0.45, uv.y));
}
