// A rainy night from inside, with a cat. Click the cat and it wakes up.
uniform float rain;    // 0..1 = 0.7 Rain
uniform vec3 night;    // color = 0.10 0.13 0.30 Night
uniform vec3 lamp;     // color = 1.0 0.66 0.32 Lamp
uniform vec3 city;     // color = 0.95 0.35 0.55 City lights

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(floor(i + vec2(1.5, 0.5))), f.x), mix(hash(floor(i + vec2(0.5, 1.5))), hash(floor(i + vec2(1.5, 1.5))), f.x), f.y);
}
float cover(float d) { return 1.0 - smoothstep(-0.0008, 0.0012, d); }
float box(vec2 p, vec2 side, float r) { vec2 d = abs(p) - side + r; return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r; }
float oval(vec2 p, vec2 r) { float k = length(p / r); return (k - 1.0) * min(r.x, r.y); }
float bone(vec2 p, vec2 a, vec2 b, float r) { vec2 q = p - a, d = b - a; return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0)) - r; }
float join(float a, float b, float k) { float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0); return mix(b, a, h) - k * h * (1.0 - h); }

// The street out of focus: discs of light.
vec3 street(vec2 p) {
    vec3 c = mix(night * 1.5 + city * 0.10, night * 0.45, smoothstep(0.35, -0.45, p.y));
    c += city * 0.14 * exp(-abs(p.y - 0.25) * 4.0);
    // Buildings, just a hint.
    float roof = 0.02 + 0.16 * noise(vec2(floor(p.x * 7.0), 3.0));
    c = mix(c, night * 0.55, 0.6 * smoothstep(-0.02, 0.02, p.y + roof));
    for (int k = 0; k < 2; k++) {
        float n = float(k), cell = 0.105 + 0.07 * n;
        vec2 g = p / cell + n * 7.3, id = floor(g);
        for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
            // The biggest disc does not get here from there.
            vec2 apart = abs(vec2(float(i), float(j)) + 0.5 - fract(g));
            if (max(apart.x, apart.y) > 0.825) continue;
            vec2 at = floor(id + vec2(float(i), float(j)) + 0.5);
            float h = hash(at + n * 31.0);
            if (h < 0.45 + 0.2 * n) continue;
            vec2 q = (at - n * 7.3 + 0.5 + 0.6 * (vec2(hash(at + 3.1), hash(at + 7.7)) - 0.5)) * cell;
            float r = cell * (0.26 + 0.24 * hash(at + 5.0)), d = length(p - q);
            if (d > r * 1.05 || q.y < -0.14 + 0.1 * hash(at + 1.3)) continue;
            float on = 0.65 + 0.35 * sin(time * (0.3 + h) + h * 40.0) + 0.5 * bass * step(0.8, h);
            vec3 tone = h > 0.86 ? vec3(0.35, 0.75, 1.0) : h > 0.68 ? city : vec3(1.0, 0.72, 0.38);
            c += tone * on * (0.17 + 0.14 * smoothstep(r * 0.65, r * 0.97, d)) * (1.0 - smoothstep(r * 0.94, r * 1.03, d));
        }
    }
    // A car goes by every so often.
    float s = fract(time * 0.045) * 2.6 - 1.3;
    for (int i = 0; i < 2; i++) c += vec3(1.0, 0.9, 0.7) * 0.5 * (1.0 - smoothstep(0.024, 0.032, length(p - vec2(s + 0.075 * float(i), 0.30))));
    return c;
}

// Drops: where they bend the light to (xy), how much there is (z), and the trail that wipes the mist (w).
vec4 drops(vec2 p, float cell, float speed, float seed) {
    vec2 g = p / vec2(cell, cell * 3.6);
    float id = floor(g.x) + seed * 17.0, h = hash(vec2(id, seed));
    g.y -= time * speed * (0.6 + 0.8 * h) + h * 11.0;
    float row = floor(g.y), k = hash(vec2(id, row));
    vec2 f = vec2(fract(g.x) - 0.5, fract(g.y));
    if (k > rain * 0.85) return vec4(0);
    float t = time * 0.7 + k * 40.0;
    // It slides in fits and starts.
    vec2 at = vec2((k - 0.4) * 0.5 + 0.06 * sin(f.y * 14.0 + k * 20.0), 0.60 + 0.24 * (sin(t) + 0.5 * sin(t * 2.0)) * 0.6);
    vec2 d = (f - at) * vec2(1.0, 3.6);
    float r = 0.13 + 0.10 * hash(vec2(row, id)), l = length(d * vec2(1.0, 0.86));
    float drop = 1.0 - smoothstep(r * 0.82, r, l);
    float above = step(f.y, at.y) * smoothstep(0.02, 0.2, f.y);
    float trail = above * (1.0 - smoothstep(r * 0.4, r * 0.8, abs(d.x)));
    vec2 b = vec2(d.x, fract(f.y * 9.0) - 0.5);
    float beads = above * (1.0 - smoothstep(r * 0.25, r * 0.42, length(b * vec2(1.0, 0.42))));
    return vec4(d / r * drop + b / r * beads * 0.8, max(drop, beads), trail);
}

// The glass, with the rain and the street behind.
vec3 glass(vec2 p) {
    vec4 a = drops(p, 0.052, 0.16, 1.0), b = drops(p + 0.31, 0.034, 0.10, 2.0);
    vec2 cell = floor(p / 0.017), f = fract(p / 0.017) - 0.5;
    float h = hash(cell), life = fract(time * 0.07 * (0.5 + h) + h * 9.0);
    vec2 q = f - (vec2(hash(cell + 2.0), hash(cell + 4.0)) - 0.5) * 0.5;
    float tiny = step(h, 0.55 * rain) * (1.0 - smoothstep(0.13, 0.20, length(q))) * smoothstep(0.0, 0.1, life) * (1.0 - smoothstep(0.7, 1.0, life));
    vec2 bend = a.xy * 0.075 + b.xy * 0.055 + q * tiny * 0.28;
    float wet = max(max(a.z, b.z), tiny), clean = max(max(a.w, b.w), wet);
    vec3 c = street(p + bend * -1.0);
    // Mist on the glass, cleaner where drops went by.
    float mist = 0.30 * (1.0 - clean) * smoothstep(-0.6, 0.5, p.y + 0.2 * noise(p * 4.0));
    c = mix(c, night * 0.9 + city * 0.16 + lamp * 0.05, mist);
    c += wet * 0.10 * smoothstep(0.2, -1.0, bend.y * 14.0) + wet * lamp * 0.05;
    // Warm reflection of the lamp.
    c += lamp * 0.13 * exp(-length((p - vec2(-0.56, 0.02)) * vec2(1.0, 0.8)) * 4.0);
    return c;
}

vec4 effect(vec2 uv) {
    float ratio = size.x / size.y;
    vec2 p = (uv - 0.5) * vec2(ratio, 1.0);
    float flicker = 0.97 + 0.03 * sin(time * 2.1) * sin(time * 3.7);

    // The room: frame, sill and curtains.
    vec2 w = p - vec2(0.0, -0.075);
    float hole = box(w, vec2(0.70, 0.385), 0.012);
    // Behind the wall, the curtains and the sill there is nothing to work out.
    vec3 c = hole < 0.002 && p.y < 0.34 && abs(p.x) < 0.70 ? glass(p) : vec3(0);
    float bars = min(abs(w.x) - 0.011, abs(w.y + 0.10) - 0.009);
    float away = length(p - vec2(-0.60, 0.10));
    vec3 warm = lamp * flicker * (0.62 * exp(-away * 2.3) + 0.05);
    vec3 wood = mix(vec3(0.33, 0.20, 0.15), vec3(0.42, 0.27, 0.19), noise(vec2(p.x * 3.0, p.y * 60.0)));
    vec3 frame = wood * (warm * 1.7 + night * 0.55);
    float solid = max(cover(-hole), cover(bars) * cover(hole));
    c = mix(c * (1.0 - 0.45 * smoothstep(-0.05, 0.0, hole)), frame * (0.85 + 0.6 * smoothstep(0.012, 0.0, abs(hole - 0.006))), solid);
    vec3 wall = (vec3(0.30, 0.22, 0.30) + 0.02 * noise(p * 90.0)) * (warm * 2.3 + night * 0.34);
    c = mix(c, wall, cover(-box(w, vec2(0.745, 0.43), 0.015)));
    if (abs(p.x) > 0.56) for (int i = 0; i < 2; i++) {
        float side = float(i) * 2.0 - 1.0, x = p.x * side;
        float edge = 0.655 + 0.035 * sin(p.y * 3.0 + 0.4 + 0.12 * sin(time * 0.35 + float(i))) - 0.05 * smoothstep(-0.1, 0.4, p.y);
        float fold = 0.5 + 0.5 * sin(x * 95.0 + sin(p.y * 4.0) * 1.2);
        vec3 cloth = vec3(0.48, 0.17, 0.24) * (0.45 + 0.75 * fold) * (warm * 2.0 + night * 0.42);
        c = mix(c, cloth, cover(edge - x) * cover(x - 0.86) * cover(p.y - 0.5));
    }
    // String lights.
    float wire = -0.435 + 0.045 * cos(p.x * 4.6);
    c = mix(c, vec3(0.05), cover(abs(p.y - wire) - 0.0012));
    float n = floor(p.x / 0.115 + 0.5), bx = n * 0.115;
    vec2 bulb = p - vec2(bx, -0.435 + 0.045 * cos(bx * 4.6) + 0.014);
    float glow = (0.55 + 0.45 * sin(time * 0.8 + n * 2.1)) * 0.8 + 0.7 * bands[int(mod(n + 32.0, 16.0))];
    c += lamp * glow * (0.55 * exp(-length(bulb) * 34.0) + 0.9 * cover(oval(bulb, vec2(0.0075, 0.011))));

    // The sill.
    float top = 0.338;
    vec3 board = mix(vec3(0.40, 0.25, 0.17), vec3(0.50, 0.33, 0.22), noise(vec2(p.x * 2.0, p.y * 45.0))) * (warm * 2.2 + night * 0.5 + 0.02);
    board *= 1.0 - 0.45 * smoothstep(top + 0.045, top + 0.055, p.y);
    board += lamp * 0.05 * exp(-abs(p.y - top) * 160.0);
    // Shadows of what stands on it.
    float shadow = exp(-pow(length((p - vec2(0.30, top + 0.022)) / vec2(0.21, 0.022)), 2.0)) + exp(-pow(length((p - vec2(-0.27, top + 0.022)) / vec2(0.075, 0.016)), 2.0)) + exp(-pow(length((p - vec2(-0.60, top + 0.025)) / vec2(0.10, 0.018)), 2.0));
    c = mix(c, board * (1.0 - 0.6 * min(shadow, 1.0)), step(top, p.y));

    // The lamp.
    vec2 l = p - vec2(-0.60, top + 0.02);
    if (abs(l.x) < 0.13 && p.y > -0.02) {
    vec3 metal = vec3(0.30, 0.18, 0.12) * (warm * 2.0 + 0.25);
    c = mix(c, metal, cover(min(oval(l, vec2(0.058, 0.013)), box(l + vec2(0.0, 0.085), vec2(0.006, 0.085), 0.004))));
    vec2 k = l + vec2(0.0, 0.225);
    float shade = max(abs(k.x) - 0.062 - k.y * 0.42, abs(k.y) - 0.072);
    c = mix(c, lamp * flicker * (0.92 + 0.35 * exp(-length(k - vec2(0.0, 0.03)) * 14.0) - 0.05 * sin(k.x * 130.0)), cover(shade));
    }
    c += lamp * flicker * 0.42 * exp(-length(l + vec2(0.0, 0.20)) * 5.5);

    // A mug with steam.
    vec2 m = p - vec2(-0.27, top - 0.028);
    if (abs(m.x) < 0.13 && m.y > -0.32) {
    float cup = min(box(m, vec2(0.036, 0.044), 0.012), max(abs(length((m - vec2(0.040, -0.002)) * vec2(1.0, 0.85)) - 0.022) - 0.0055, -m.x + 0.03));
    vec3 clay = vec3(0.32, 0.55, 0.60) * (warm * 2.4 + night * 0.9) * (1.25 - 9.0 * max(m.x + 0.01, 0.0));
    clay = mix(clay, vec3(0.92, 0.88, 0.80) * (warm * 2.2 + night * 0.7), cover(abs(m.y - 0.004) - 0.007) * step(abs(m.x), 0.036));
    c = mix(c, clay, cover(cup));
    float rise = -(m.y + 0.05);
    if (rise > 0.0) {
        float sway = 0.022 * sin(rise * 22.0 - time * 1.1) * smoothstep(0.0, 0.12, rise) + 0.012 * sin(rise * 41.0 - time * 1.7);
        float puff = exp(-pow((m.x - sway) / (0.012 + rise * 0.10), 2.0)) * (1.0 - smoothstep(0.08, 0.24, rise));
        c += (lamp * 0.5 + 0.3) * puff * 0.30 * (0.5 + 0.8 * noise(vec2(m.x * 40.0, rise * 24.0 - time * 1.2)));
    }
    }

    // A plant.
    vec2 t = p - vec2(0.585, top + 0.012);
    if (abs(t.x) < 0.23 && t.y > -0.30 && t.y < 0.03) {
    float pot = max(abs(t.x) - 0.052 + t.y * -0.10 - 0.004, abs(t.y + 0.042) - 0.042);
    for (int i = 0; i < 9; i++) {
        float s = float(i), turn = (s - 4.0) * 0.30 + 0.03 * sin(time * 0.6 + s), len = 0.17 - 0.012 * abs(s - 4.0) + 0.03 * hash(vec2(s, 2.0));
        vec2 e = t + vec2(0.0, 0.085);
        e = mat2(cos(turn), sin(turn), -sin(turn), cos(turn)) * e;
        float up = -e.y / len, wide = 0.030 * sin(clamp(up, 0.0, 1.0) * 3.14159) * (1.15 - 0.4 * up);
        float leaf = max(abs(e.x + 0.030 * up * up * sign(s - 4.0)) - wide, max(e.y, -e.y - len));
        vec3 green = mix(vec3(0.10, 0.30, 0.16), vec3(0.24, 0.50, 0.24), mod(s, 2.0)) * (0.75 + 0.35 * smoothstep(0.0, 0.004, abs(e.x + 0.030 * up * up * sign(s - 4.0))));
        c = mix(c, green * (warm * 2.6 + night * 1.5 + 0.10), cover(leaf));
    }
    c = mix(c, vec3(0.62, 0.32, 0.22) * (warm * 2.6 + night * 1.1) * (1.1 - 5.0 * max(t.x, 0.0)), cover(pot));
    }

    // The cat, asleep on the sill until it is touched.
    float awake = smoothstep(0.0, 0.35, since) * (1.0 - smoothstep(6.0, 6.8, since));
    float breath = sin(time * 1.35) * (1.0 - 0.4 * awake);
    vec2 z = p - vec2(0.29, top + 0.008);
    if (z.x > -0.26 && z.x < 0.25 && z.y > -0.28 && z.y < 0.09) {
    vec3 fur = vec3(0.17, 0.15, 0.20);
    vec2 bodyAt = z + vec2(-0.015, 0.058);
    float cat = oval(bodyAt, vec2(0.150, 0.066 + 0.0025 * breath));
    cat = join(cat, oval(z + vec2(-0.085, 0.055), vec2(0.075, 0.062 + 0.002 * breath)), 0.03);
    vec2 head = z + vec2(0.120, 0.052 + 0.050 * awake + 0.0012 * breath);
    float tilt = 0.10 * awake * sin(time * 0.9) - 0.12 * (1.0 - awake);
    head = mat2(cos(tilt), sin(tilt), -sin(tilt), cos(tilt)) * head;
    float skull = oval(head, vec2(0.056, 0.046));
    float twitch = 0.012 * pow(max(sin(time * 0.7), 0.0), 40.0) + 0.007 * beat;
    vec2 ear = vec2(abs(head.x) - 0.034, head.y + 0.040);
    float ears = max(abs(ear.x + ear.y * 0.12) - 0.021 - ear.y * 0.62, max(-ear.y - 0.034 - twitch, ear.y - 0.02));
    float face = min(skull, ears);
    float tail = 1e3;
    vec2 last = vec2(0.150, -0.030);
    for (int i = 1; i <= 7; i++) {
        float s = float(i) / 7.0;
        vec2 next = vec2(0.150 + 0.060 * sin(s * 2.6) - 0.05 * s * s, -0.030 + 0.075 * s * s + 0.010 * sin(time * (1.1 + awake) - s * 3.0) * s);
        tail = min(tail, bone(z, last, next, 0.0145 - 0.004 * s));
        last = next;
    }
    float paws = min(oval(z + vec2(0.075, 0.010), vec2(0.036, 0.013)), oval(z + vec2(0.120, 0.008), vec2(0.030, 0.011)));
    float all = min(min(join(cat, face, 0.014), tail), paws);
    float rim = smoothstep(-0.016, 0.0, all) * smoothstep(0.12, -0.12, z.x + z.y);
    vec3 coat = fur * (warm * 1.6 + night * 1.1 + 0.10) + lamp * 0.42 * rim * flicker + night * 0.5 * smoothstep(-0.012, 0.0, all) * smoothstep(0.0, 0.15, z.x);
    coat *= 0.92 + 0.16 * noise(z * vec2(240.0, 90.0));
    coat = mix(coat, fur * 0.35, cover(abs(skull) - 0.0012) * cover(cat + 0.004) * 0.7);
    coat = mix(coat, vec3(0.75, 0.42, 0.42) * (warm + 0.35), cover(max(abs(ear.x + ear.y * 0.12) - 0.010 - ear.y * 0.55, max(-ear.y - 0.020, ear.y - 0.006))) * 0.7);
    // Closed eyes are two curves; open ones shine.
    vec2 e = vec2(abs(head.x) - 0.022, head.y + 0.002);
    float shut = abs(e.y - 0.004 + 90.0 * e.x * e.x * 0.35) - 0.0013;
    float blink = 1.0 - 0.95 * pow(max(sin(time * 1.7 + 1.0), 0.0), 60.0);
    coat = mix(coat, vec3(0.62, 0.50, 0.45) * (warm + 0.35), cover(max(shut, abs(e.x) - 0.011)) * (1.0 - awake));
    float lid = oval(e, vec2(0.0125, 0.0115 * max(awake * blink, 0.08)));
    vec2 look = vec2(0.004 * sin(time * 0.8), 0.0);
    vec3 iris = mix(vec3(0.98, 0.80, 0.25), vec3(0.45, 0.80, 0.35), smoothstep(-0.012, 0.012, e.y));
    iris = mix(iris, vec3(0.02), cover(oval(vec2(head.x - sign(head.x) * 0.022, e.y) - look, vec2(0.0042, 0.0095))));
    iris += 0.8 * cover(length(e - vec2(-0.004, -0.004)) - 0.0018);
    coat = mix(coat, iris, cover(lid) * step(0.05, awake));
    coat = mix(coat, vec3(0.85, 0.48, 0.48) * (warm + 0.4), cover(oval(head - vec2(0.0, 0.0135), vec2(0.0048, 0.0032))));
    c = mix(c, coat, cover(all));
    // Whiskers, and a “z” now and then.
    vec2 v = vec2(abs(head.x) - 0.020, head.y - 0.016);
    float hair = min(abs(v.y + v.x * 0.16), abs(v.y - 0.004 - v.x * 0.10)) - 0.00045;
    c = mix(c, vec3(0.75) * (warm + 0.3), cover(max(hair, max(-v.x, v.x - 0.048))) * 0.55);
    for (int i = 0; i < 2; i++) {
        float s = fract(time * 0.16 + float(i) * 0.5), g = 0.013 + 0.010 * s;
        vec2 o = (z - vec2(-0.165 - 0.05 * s + 0.012 * sin(s * 9.0), -0.115 - 0.13 * s)) / g;
        float line = min(min(abs(o.y + 0.8), abs(o.y - 0.8)), abs(o.x + o.y) * 0.7) - 0.17;
        c = mix(c, vec3(0.95, 0.90, 1.0), (1.0 - smoothstep(0.0, 0.14, max(line, max(abs(o.x), abs(o.y)) - 0.95))) * sin(s * 3.14159) * 0.75 * (1.0 - awake));
    }
    }
    c *= 1.0 - 0.30 * smoothstep(0.35, 1.05, length(p * vec2(0.9, 1.1)));
    return vec4(c, 1.0);
}
