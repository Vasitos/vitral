// Ripples on the water from the center of its area.
uniform vec3 color; // color = 0.55 1.00 0.85 Color

vec4 effect(vec2 uv) {
    // By then the last ring is out of its area.
    if (since > 3.8) return vec4(0);
    vec2 p = (uv - 0.5) * 2.0;
    float d = length(p), light = 0.0;
    for (int i = 0; i < 4; i++) {
        float t = since - float(i) * 0.28;
        if (t > 0.0) light += smoothstep(0.035, 0.0, abs(d - t * 0.36)) * exp(-t * 1.1);
    }
    return vec4(color, light * 0.8 * smoothstep(1.0, 0.7, d));
}
