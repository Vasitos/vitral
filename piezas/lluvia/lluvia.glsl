uniform vec3 color;        // color = 0.70 0.82 1.00 Color
uniform float cantidad;    // 0..1 = 0.5 Cantidad
uniform float velocidad;   // 0.2..3 = 1 Velocidad
uniform float inclinacion; // -0.5..0.5 = 0.12 Inclinación

float azar(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

vec4 efecto(vec2 uv) {
    vec2 p = uv * tamano / 1080.0;
    p.x += p.y * inclinacion;
    float luz = 0.0;
    for (int i = 0; i < 3; i++) {
        float n = float(i), cerca = 1.0 - n * 0.27;
        float columna = floor(p.x * (45.0 + n * 38.0));
        float r = azar(vec2(columna, n));
        float y = p.y * 1.3 / cerca - tiempo * velocidad * (1.7 + r) * cerca + r * 50.0;
        float hay = step(azar(vec2(columna + 0.5, floor(y) + n * 9.0)), cantidad * 0.7 + 0.3 * volumen * cantidad);
        float x = abs(fract(p.x * (45.0 + n * 38.0)) - 0.5);
        float largo = fract(y);
        luz += hay * smoothstep(0.09, 0.0, x) * smoothstep(0.80, 0.985, largo) * smoothstep(1.0, 0.99, largo) * cerca * 1.1;
    }
    return vec4(color, luz);
}
