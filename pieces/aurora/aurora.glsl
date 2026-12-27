uniform vec3 color1;   // color = 0.20 0.95 0.62 Bottom color
uniform vec3 color2;   // color = 0.50 0.30 1.00 Top color
uniform vec3 sky;      // color = 0.02 0.03 0.10 Sky color
uniform float opacity; // 0..1 = 1 Sky opacity
uniform float speed;   // 0..3 = 1 Speed
uniform float height;  // 0.1..0.9 = 0.55 Height

float random(float n) { return fract(sin(n * 91.17) * 43758.5); }
float soft(float x) { float i = floor(x), f = fract(x); return mix(random(i), random(floor(i + 1.5)), f * f * (3.0 - 2.0 * f)); }

vec4 effect(vec2 uv) {
    float t = time * speed * 0.12;
    vec3 light = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        float n = float(i);
        float x = uv.x * (2.2 + n * 0.9) + n * 7.3 + t * (0.7 + n * 0.25);
        float foot = height + 0.17 * (soft(x) - 0.5) + 0.06 * sin(x * 2.0 + t * 3.0) + n * 0.045;
        float d = foot - uv.y;
        // Starts sharply at the bottom and fades upwards, in strands.
        float curtain = smoothstep(-0.015, 0.03, d) * exp(-max(d, 0.0) * (6.5 - 2.5 * bass));
        float strands = 0.55 + 0.45 * soft(uv.x * 70.0 + n * 40.0 + t * 9.0 + 6.0 * soft(x * 3.0));
        light += mix(color1, color2, clamp(d * 3.2 + n * 0.1, 0.0, 1.0)) * curtain * strands * (0.36 + 0.22 * volume);
    }
    float a = clamp(max(light.r, max(light.g, light.b)), 0.0, 1.0);
    vec3 back = sky * (0.6 + 0.9 * uv.y);
    float total = max(a, opacity);
    return vec4((back * opacity * (1.0 - a) + light) / max(total, 0.001), total);
}
