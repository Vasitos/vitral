uniform vec3 color;  // color = 0.60 0.90 1.00 Color
uniform float speed; // 0.2..3 = 1 Speed
uniform float rings; // 1..6 = 3 Rings

vec4 effect(vec2 uv) {
    vec2 p = (uv - 0.5) * 2.0 * size / min(size.x, size.y);
    float d = length(p), light = 0.0;
    for (int i = 0; i < int(rings); i++) {
        float t = since * speed - float(i) * 0.16;
        if (t > 0.0) light += exp(-t * 2.4) * smoothstep(0.05 + t * 0.03, 0.0, abs(d - t * 0.9));
    }
    // At rest a dot remains, to show where to click.
    light += (0.35 + 0.15 * sin(time * 2.0)) * smoothstep(0.05, 0.02, d);
    return vec4(color, light * smoothstep(1.0, 0.85, d));
}
