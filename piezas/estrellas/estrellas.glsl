uniform vec3 color;      // color = 0.85 0.90 1.00 Color
uniform vec3 cielo;      // color = 0.02 0.02 0.07 Color del cielo
uniform float opacidad;  // 0..1 = 1 Opacidad del cielo
uniform float cantidad;  // 0..1 = 0.5 Cantidad
uniform float deriva;    // 0..5 = 0.6 Movimiento

vec3 azar(vec2 p) {
    vec3 q = vec3(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)), dot(p, vec2(419.2, 371.9)));
    return fract(sin(q) * 43758.5453);
}

vec4 efecto(vec2 uv) {
    float luz = 0.0;
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        vec2 p = uv * tamano / (52.0 + 34.0 * n) + vec2(tiempo * deriva * 0.05 * (n + 1.0), n * 31.0);
        vec2 celda = floor(p);
        vec3 r = azar(celda);
        if (r.z > cantidad * 0.75) continue;
        float titila = 0.55 + 0.45 * sin(tiempo * (1.0 + r.x * 3.0) + r.y * 40.0) + agudos * r.y;
        float d = length(fract(p) - 0.2 - 0.6 * r.xy);
        luz += titila * smoothstep(0.045 + 0.03 * r.x, 0.0, d) + titila * 0.12 * smoothstep(0.2, 0.0, d);
    }
    luz = clamp(luz, 0.0, 1.0);
    float todo = max(luz, opacidad);
    return vec4((cielo * (0.7 + uv.y) * opacidad * (1.0 - luz) + color * luz) / max(todo, 0.001), todo);
}
