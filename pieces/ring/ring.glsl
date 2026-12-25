uniform vec3 color1;  // color = 1.00 0.55 0.75 Color 1
uniform vec3 color2;  // color = 0.45 0.65 1.00 Color 2
uniform float radius; // 0.1..0.4 = 0.24 Radius
uniform float amount; // 24..180 = 96 Number of rays
uniform float turn;   // -2..2 = 0.3 Spin

vec4 effect(vec2 uv) {
    vec2 p = (uv - 0.5) * size / min(size.x, size.y);
    float d = length(p), a = atan(p.y, p.x) / 6.28318 + 0.5 + time * turn * 0.03;
    float n = floor(amount), i = floor(fract(a) * n);
    // Back and forth over the bands, so the circle closes without a jump.
    float x = abs(i / n * 2.0 - 1.0) * 15.0;
    int b = int(x);
    float v = mix(bands[b], bands[min(b + 1, 15)], fract(x));
    float r = radius * (1.0 + 0.07 * beat);
    float reach = 0.006 + 0.17 * v;
    float side = abs(fract(a * n) - 0.5) * 6.28318 * d / n;
    float thick = 3.14159 * r / n * 0.55;
    float ray = smoothstep(thick + 0.0015, thick - 0.0015, side) * smoothstep(r - 0.002, r, d) * smoothstep(r + reach + 0.002, r + reach, d);
    float hoop = smoothstep(0.004, 0.0, abs(d - r + 0.012));
    float glow = 0.22 * bass * exp(-abs(d - r) * 16.0);
    return vec4(mix(color1, color2, 0.5 + 0.5 * sin(a * 6.28318 * 2.0)), max(max(ray, hoop * 0.8), glow));
}
