uniform vec3 sol1;       // color = 1.00 0.85 0.35 Sol, arriba
uniform vec3 sol2;       // color = 1.00 0.25 0.55 Sol, abajo
uniform vec3 linea;      // color = 0.35 0.85 1.00 Líneas
uniform vec3 cielo;      // color = 0.09 0.04 0.22 Cielo
uniform float velocidad; // 0..4 = 1 Velocidad

float azar(float n) { return fract(sin(n * 127.1) * 43758.5); }
float monte(float x) { float i = floor(x), f = fract(x); return mix(azar(i), azar(i + 1.0), f); }

vec4 efecto(vec2 uv) {
    float ancho = tamano.x / tamano.y;
    vec2 p = vec2((uv.x - 0.5) * ancho, uv.y);
    float horizonte = 0.62;
    vec3 c = mix(cielo * 0.4, mix(cielo, sol2, 0.45), smoothstep(0.0, horizonte, uv.y));
    // El sol, con sus franjas.
    float r = 0.25 + 0.012 * golpe;
    vec2 s = p - vec2(0.0, 0.40);
    float d = length(s);
    c += sol2 * 0.35 * exp(-max(d - r, 0.0) * 7.0) * (0.7 + 0.5 * graves);
    float franja = step(0.0, s.y) * step(fract(s.y * 26.0 - tiempo * 0.15 * velocidad), s.y * 2.6);
    c = mix(c, mix(sol1, sol2, smoothstep(-r, r * 0.8, s.y)), smoothstep(r, r - 0.004, d) * (1.0 - franja));
    // Montañas a los lados.
    float alto = (0.03 + 0.15 * monte(p.x * 7.0 + 40.0)) * smoothstep(0.22, 0.65, abs(p.x));
    float cima = horizonte - alto;
    if (uv.y > cima && uv.y < horizonte) c = mix(cielo * 0.55, linea, 0.8 * smoothstep(0.006, 0.0, uv.y - cima));
    if (uv.y >= horizonte) {
        float z = 0.09 / (uv.y - horizonte + 0.004);
        vec2 g = vec2(p.x * z * 5.0, z * 5.0 + tiempo * velocidad * 1.4);
        vec2 lejos = abs(fract(g) - 0.5);
        vec2 grosor = vec2(0.012, 0.02) * (1.0 + z * 1.6);
        vec2 l = smoothstep(0.5 - grosor * 2.0, vec2(0.5), lejos);
        float niebla = exp(-z * 0.32);
        c = mix(cielo * 0.35, linea, clamp(max(l.x, l.y) * niebla * (0.75 + 0.6 * graves), 0.0, 1.0));
        c += sol2 * 0.30 * exp(-(uv.y - horizonte) * 12.0);
    }
    return vec4(c, 1.0);
}
