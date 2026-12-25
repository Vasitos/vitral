uniform vec3 color;      // color = 0.75 0.80 0.92 Color
uniform float densidad;  // 0..1 = 0.55 Densidad
uniform float velocidad; // 0..4 = 1 Velocidad
uniform float altura;    // 0..1 = 0.35 Desde qué altura

float azar(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float ruido(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(azar(i), azar(i + vec2(1, 0)), f.x), mix(azar(i + vec2(0, 1)), azar(i + vec2(1, 1)), f.x), f.y);
}

vec4 efecto(vec2 uv) {
    vec2 p = vec2(uv.x * tamano.x / tamano.y, uv.y) * 2.6;
    float t = tiempo * velocidad * 0.06, n = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) {
        n += a * ruido(p + vec2(t * float(i + 1), t * 0.3));
        p *= 2.0;
        a *= 0.5;
    }
    return vec4(color, smoothstep(0.25, 0.8, n) * densidad * smoothstep(altura - 0.25, altura + 0.45, uv.y));
}
