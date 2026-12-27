uniform vec3 hot;    // color = 1.00 0.62 0.24 Disk
uniform vec3 edge;   // color = 0.85 0.16 0.22 Edge of the disk
uniform vec3 nebula; // color = 0.16 0.10 0.36 Nebula
uniform float speed; // 0..3 = 1 Speed
uniform float hole;  // 0.08..0.25 = 0.15 Size

const float TURN = 6.2831853;
float random2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float soft(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(random2(i), random2(floor(i + vec2(1.5, 0.5))), f.x), mix(random2(floor(i + vec2(0.5, 1.5))), random2(floor(i + 1.5)), f.x), f.y);
}
// Noise that closes on itself: `n` cells per turn.
float rings(float r, float a, float n) {
    vec2 p = vec2(r, a / TURN * n), i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    float b0 = mod(i.y, n), b1 = mod(i.y + 1.0, n);
    return mix(mix(random2(vec2(i.x, b0)), random2(vec2(floor(i.x + 1.5), b0)), f.x), mix(random2(vec2(i.x, b1)), random2(vec2(floor(i.x + 1.5), b1)), f.x), f.y);
}
// Gas of the disk: r goes from 0 (inside) to 1 (outside).
vec3 gas(float r, float a) {
    if (r <= 0.0 || r >= 1.0) return vec3(0.0);
    float t = time * speed;
    float strands = rings(r * 34.0, a + t * 0.55, 7.0) * 0.45 + rings(r * 15.0 + 9.0, a + t * 0.36, 11.0) * 0.35 + rings(r * 70.0, a + t * 0.8, 5.0) * 0.20;
    float band = bands[int(clamp(r * 16.0, 0.0, 15.0))];
    float light = smoothstep(0.0, 0.07, r) * pow(1.0 - r, 1.5) * (0.30 + 1.9 * strands * strands) * (1.15 + 0.7 * bass + 1.1 * band);
    vec3 tone = mix(vec3(1.0, 0.93, 0.80), mix(hot, edge, smoothstep(0.25, 0.95, r)), smoothstep(0.0, 0.30, r));
    return tone * light * 1.6;
}

vec4 effect(vec2 uv) {
    vec2 p = vec2((uv.x - 0.5) * size.x / size.y, uv.y - 0.5);
    float g = -0.16; p = mat2(cos(g), -sin(g), sin(g), cos(g)) * p;
    float R = hole * (1.0 + 0.015 * beat), r = length(p), a = atan(p.y, p.x);
    // The sky behind bends near the hole.
    vec2 q = p * (1.0 - 1.35 * R * R / max(r * r, R * R * 0.9));
    float spin = time * speed * 0.006; q = mat2(cos(spin), -sin(spin), sin(spin), cos(spin)) * q;
    float cloud = soft(q * 2.6 + 4.0) * 0.55 + soft(q * 6.0) * 0.30 + soft(q * 14.0) * 0.15;
    vec3 c = nebula * (0.12 + 1.5 * cloud * cloud) + edge * 0.16 * pow(soft(q * 3.2 + 20.0), 3.0);
    for (int i = 0; i < 2; i++) {
        vec2 e = q * (38.0 + 34.0 * float(i)) + 50.0, id = floor(e);
        float s = random2(id + float(i) * 9.0);
        vec2 spot = fract(e) - 0.25 - 0.5 * vec2(random2(id + 3.0), random2(id + 7.0));
        if (s > 0.80) c += mix(vec3(0.75, 0.85, 1.0), vec3(1.0, 0.86, 0.7), fract(s * 40.0)) * smoothstep(0.03 + 0.5 * (s - 0.80), 0.0, length(spot)) * (0.6 + 0.4 * sin(time + s * 700.0) + treble);
    }
    // One side comes towards you and shines more.
    float side = 1.0 - 0.52 * p.x / max(r, 0.001);
    float halo = exp(-max(r - R, 0.0) * 6.5);
    c += (hot * 0.20 + edge * 0.10) * halo * (0.7 + 0.8 * bass);
    // The back of the disk shows bent above and below.
    float above = smoothstep(0.35, -0.75, p.y / max(r, 0.001));
    float thick = R * mix(0.34, 1.05, above);
    c += gas((r - R * 1.05) / thick, a) * mix(0.50, 0.95, above) * side;
    c *= smoothstep(R * 0.985, R * 1.02, r);
    c += vec3(1.0, 0.86, 0.66) * smoothstep(R * 0.030, 0.0, abs(r - R * 1.035)) * (0.75 + 0.5 * beat) * (0.6 + 0.4 * side);
    // The disk from the front: only the near half passes in front.
    vec2 d = vec2(p.x, p.y / 0.135);
    float rd = length(d);
    float front = max(smoothstep(-0.004, 0.006, p.y), smoothstep(R * 1.25, R * 1.7, abs(p.x)));
    vec3 disk = gas((rd - R * 1.45) / (R * 3.6), atan(d.y, d.x)) * side * front;
    c = c * (1.0 - 0.75 * clamp(disk.r, 0.0, 1.0)) + disk;
    // On click it swallows something: flash and wave.
    float t = since;
    if (t < 4.0) {
        c += hot * smoothstep(0.045, 0.0, abs(r - R - t * 0.42)) * exp(-t * 1.5) * 0.9;
        float jet = smoothstep(0.012 + 0.05 * abs(p.y), 0.0, abs(p.x)) * smoothstep(R * 0.95, R * 1.3, abs(p.y)) * smoothstep(t * 1.4, t * 1.4 - 0.2, abs(p.y));
        c += vec3(0.55, 0.75, 1.0) * jet * exp(-t * 1.2) * 1.1;
    }
    return vec4(1.0 - exp(-c * 1.35), 1.0);
}
