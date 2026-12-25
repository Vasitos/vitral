uniform vec3 color1;      // color = 0.40 0.75 1.00 Bottom color
uniform vec3 color2;      // color = 0.95 0.45 0.90 Top color
uniform float amount;     // 8..64 = 32 Number of bars
uniform float spacing;    // 0..0.8 = 0.35 Spacing
uniform float reflection; // 0..0.5 = 0.2 Reflection

float band(float x) {
    float n = clamp(x, 0.0, 1.0) * 15.0;
    int i = int(n);
    return mix(bands[i], bands[min(i + 1, 15)], fract(n));
}

vec4 effect(vec2 uv) {
    float n = floor(amount), i = floor(uv.x * n), ground = 1.0 - reflection;
    float tall = max(band(i / (n - 1.0)), 0.015) * ground;
    float wide = 1.0 - spacing;
    float x = abs(fract(uv.x * n) - 0.5) * 2.0;
    float edge = fwidth(uv.x * n) * 2.0;
    float inside = smoothstep(wide + edge, wide - edge, x);
    float y = ground - uv.y;
    vec3 c = mix(color1, color2, clamp(abs(y) / ground, 0.0, 1.0));
    if (y >= 0.0) return vec4(c, inside * step(y, tall) * 0.95);
    return vec4(c, inside * step(-y, tall * 0.6) * 0.3 * (1.0 + y / max(reflection, 0.001)));
}
