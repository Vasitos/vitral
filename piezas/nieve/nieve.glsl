uniform vec3 color;      // color = 1.00 1.00 1.00 Color
uniform float cantidad;  // 0..1 = 0.5 Cantidad
uniform float velocidad; // 0..3 = 0.7 Velocidad
uniform float copo;      // 0.4..2.5 = 1 Tamaño
uniform float viento;    // -2..2 = 0.3 Viento

vec2 azar(vec2 p) { return fract(sin(vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)))) * 43758.5453); }

vec4 efecto(vec2 uv) {
    vec2 p = uv * tamano / 1080.0;
    float luz = 0.0;
    for (int i = 0; i < 6; i++) {
        float n = float(i), escala = 4.0 + n * 2.6;
        vec2 q = p * escala;
        q.y -= tiempo * velocidad * (0.75 + 0.1 * n);
        q.x -= tiempo * viento * 0.45 + n * 5.7;
        // Cada columna va a su propia altura, para que no se formen filas.
        q.y += azar(vec2(floor(q.x), n)).x * 40.0;
        vec2 celda = floor(q), r = azar(celda + n * 17.0);
        if (r.x * 0.9 > cantidad) continue;
        vec2 en = 0.28 + 0.44 * r.yx + vec2(0.16 * sin(tiempo * (0.6 + r.y) + r.x * 30.0), 0.0);
        float radio = copo * (0.045 + 0.05 * r.y);
        luz += smoothstep(radio, radio * 0.25, length(fract(q) - en)) * (0.95 - n * 0.11);
    }
    return vec4(color, luz * (0.85 + 0.3 * volumen));
}
