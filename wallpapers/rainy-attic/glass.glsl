// Rain on a window: drops that slide down and bend what is behind. Only where the mask is half transparent.
uniform float amount; // 0..1 = 0.6 Amount
uniform float speed;  // 0.2..3 = 1 Speed

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

// Where the drop pushes the light, and how much drop there is.
vec3 still(vec2 p) {
    vec2 i = floor(p), f = fract(p) - 0.5;
    float r = hash(i), life = fract(time * 0.05 * speed + r * 7.0);
    vec2 d = f - (vec2(hash(i + 0.31), hash(i + 0.67)) - 0.5) * 0.6;
    float wide = 0.16 * hash(i + 0.13) + 0.05, inside = smoothstep(wide, wide * 0.55, length(d));
    return vec3(d / wide, inside) * step(r, amount) * smoothstep(0.0, 0.08, life) * smoothstep(1.0, 0.7, life);
}
vec3 sliding(vec2 p, float t) {
    float column = floor(p.x), r = hash(vec2(column, 5.0));
    float y = p.y * 0.32 - t * (0.10 + 0.14 * r) + r * 9.0, row = floor(y);
    if (hash(vec2(column, row)) > amount) return vec3(0.0);
    // It sticks to the glass, and then runs.
    float at = 0.72 + 0.12 * sin(t * 1.3 + r * 40.0) + 0.06 * sin(t * 3.1 + r * 9.0);
    float x = fract(p.x) - 0.5 - 0.22 * sin(p.y * 1.7 + r * 30.0), f = fract(y);
    vec2 d = vec2(x, (f - at) / 0.32);
    float head = smoothstep(0.20, 0.10, length(d));
    float trail = smoothstep(0.09, 0.02, abs(x)) * smoothstep(at, at - 0.02, f) * smoothstep(at - 0.5, at, f);
    float beads = smoothstep(0.3, 0.6, sin(p.y * 13.0 + r * 20.0));
    return vec3(mix(vec2(x * 7.0, 0.3 * beads), d * 5.0, head), max(head, trail * beads * 0.7));
}

vec4 effect(vec2 uv) {
    float pane = smoothstep(0.5, 1.0, (1.0 - mask(uv).a) * 2.0);
    if (pane <= 0.0) return vec4(0.0);
    vec2 p = uv * vec2(size.x / size.y, 1.0);
    float t = time * speed;
    vec3 a = sliding(p * 11.0, t), b = sliding(p * 19.0 + 3.7, t * 1.2), c = still(p * 26.0);
    vec3 d = a.z > b.z ? a : b;
    d = d.z > c.z ? d : c;
    // A drop is a small lens: it shows what is behind upside down.
    vec3 seen = picture(clamp(uv - d.xy * 0.045, 0.0, 1.0)).rgb * 1.25;
    float shine = smoothstep(0.35, 0.9, dot(d.xy, vec2(-0.6, -0.75))) * 0.35;
    return vec4(seen + shine, d.z * pane);
}
