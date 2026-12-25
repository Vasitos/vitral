uniform vec3 color;   // color = 0.70 0.82 1.00 Color
uniform float amount; // 0..1 = 0.5 Amount
uniform float speed;  // 0.2..3 = 1 Speed
uniform float slant;  // -0.5..0.5 = 0.12 Slant

float random(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

vec4 effect(vec2 uv) {
    vec2 p = uv * size / 1080.0;
    p.x += p.y * slant;
    float light = 0.0;
    for (int i = 0; i < 3; i++) {
        float n = float(i), near = 1.0 - n * 0.27;
        float column = floor(p.x * (45.0 + n * 38.0));
        float r = random(vec2(column, n));
        float y = p.y * 1.3 / near - time * speed * (1.7 + r) * near + r * 50.0;
        float present = step(random(vec2(column + 0.5, floor(y) + n * 9.0)), amount * 0.7 + 0.3 * volume * amount);
        float x = abs(fract(p.x * (45.0 + n * 38.0)) - 0.5);
        float reach = fract(y);
        light += present * smoothstep(0.09, 0.0, x) * smoothstep(0.80, 0.985, reach) * smoothstep(1.0, 0.99, reach) * near * 1.1;
    }
    return vec4(color, light);
}
