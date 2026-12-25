// Una estrella fugaz por cada clic, y una sola de vez en cuando.
uniform vec3 color; // color = 0.85 1.00 0.95 Color

float azar(float n) { return fract(sin(n * 91.17) * 43758.5453); }
float estela(vec2 p, float t, float n) {
    if (t < 0.0 || t > 1.4) return 0.0;
    vec2 a = vec2(0.45 + 1.0 * azar(n), 0.03 + 0.12 * azar(n + 4.0));
    vec2 va = normalize(vec2(azar(n + 9.0) > 0.5 ? 1.0 : -1.0, 0.34));
    vec2 d = p - a - va * t * 0.62;
    float atras = -dot(d, va), lado = abs(d.x * va.y - d.y * va.x);
    float cola = step(0.0, atras) * smoothstep(0.30, 0.0, atras) * smoothstep(0.0028 * (1.0 - atras * 3.0), 0.0, lado);
    return (cola + 0.0000135 / (dot(d, d) + 0.000012)) * smoothstep(1.4, 0.7, t);
}
vec4 efecto(vec2 uv) {
    vec2 p = vec2(uv.x * tamano.x / tamano.y, uv.y);
    float cada = 17.0, n = floor(tiempo / cada);
    float clic = floor(tiempo - pulso + 0.5);
    float luz = estela(p, mod(tiempo, cada) - 3.0, n) + (pulso < 3.0 ? estela(p, pulso, clic) + estela(p, pulso - 0.35, clic + 31.0) + estela(p, pulso - 0.6, clic + 57.0) : 0.0);
    return vec4(color, luz * smoothstep(0.60, 0.40, uv.y));
}
