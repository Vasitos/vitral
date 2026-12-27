uniform vec3 sun1;   // color = 1.00 0.85 0.35 Sun, top
uniform vec3 sun2;   // color = 1.00 0.25 0.55 Sun, bottom
uniform vec3 line;   // color = 0.35 0.85 1.00 Lines
uniform vec3 sky;    // color = 0.09 0.04 0.22 Sky
uniform float speed; // 0..4 = 1 Speed

float random(float n) { return fract(sin(n * 127.1) * 43758.5); }
float ridge(float x) { float i = floor(x), f = fract(x); return mix(random(i), random(floor(i + 1.5)), f); }

vec4 effect(vec2 uv) {
    float wide = size.x / size.y;
    vec2 p = vec2((uv.x - 0.5) * wide, uv.y);
    float horizon = 0.62;
    vec3 c = mix(sky * 0.4, mix(sky, sun2, 0.45), smoothstep(0.0, horizon, uv.y));
    // The sun, with its stripes.
    float r = 0.25 + 0.012 * beat;
    vec2 s = p - vec2(0.0, 0.40);
    float d = length(s);
    c += sun2 * 0.35 * exp(-max(d - r, 0.0) * 7.0) * (0.7 + 0.5 * bass);
    float stripe = step(0.0, s.y) * step(fract(s.y * 26.0 - time * 0.15 * speed), s.y * 2.6);
    c = mix(c, mix(sun1, sun2, smoothstep(-r, r * 0.8, s.y)), smoothstep(r, r - 0.004, d) * (1.0 - stripe));
    // Mountains at the sides.
    float tall = (0.03 + 0.15 * ridge(p.x * 7.0 + 40.0)) * smoothstep(0.22, 0.65, abs(p.x));
    float top = horizon - tall;
    if (uv.y > top && uv.y < horizon) c = mix(sky * 0.55, line, 0.8 * smoothstep(0.006, 0.0, uv.y - top));
    if (uv.y >= horizon) {
        float z = 0.09 / (uv.y - horizon + 0.004);
        vec2 g = vec2(p.x * z * 5.0, z * 5.0 + time * speed * 1.4);
        vec2 away = abs(fract(g) - 0.5);
        vec2 thick = vec2(0.012, 0.02) * (1.0 + z * 1.6);
        vec2 l = smoothstep(0.5 - thick * 2.0, vec2(0.5), away);
        float fog = exp(-z * 0.32);
        c = mix(sky * 0.35, line, clamp(max(l.x, l.y) * fog * (0.75 + 0.6 * bass), 0.0, 1.0));
        c += sun2 * 0.30 * exp(-(uv.y - horizon) * 12.0);
    }
    return vec4(c, 1.0);
}
