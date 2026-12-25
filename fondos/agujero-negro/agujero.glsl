uniform vec3 caliente;   // color = 1.00 0.62 0.24 Disco
uniform vec3 borde;      // color = 0.85 0.16 0.22 Borde del disco
uniform vec3 nebulosa;   // color = 0.16 0.10 0.36 Nebulosa
uniform float velocidad; // 0..3 = 1 Velocidad
uniform float tamano_hoyo; // 0.08..0.25 = 0.15 Tamaño

const float VUELTA = 6.2831853;
float azar2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float suave(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(azar2(i), azar2(i + vec2(1, 0)), f.x), mix(azar2(i + vec2(0, 1)), azar2(i + 1.0), f.x), f.y);
}
// Ruido que se cierra al dar la vuelta: `n` celdas por giro.
float anillos(float r, float a, float n) {
    vec2 p = vec2(r, a / VUELTA * n), i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    float b0 = mod(i.y, n), b1 = mod(i.y + 1.0, n);
    return mix(mix(azar2(vec2(i.x, b0)), azar2(vec2(i.x + 1.0, b0)), f.x), mix(azar2(vec2(i.x, b1)), azar2(vec2(i.x + 1.0, b1)), f.x), f.y);
}
// Gas del disco: r va de 0 (adentro) a 1 (afuera).
vec3 gas(float r, float a) {
    if (r <= 0.0 || r >= 1.0) return vec3(0.0);
    float t = tiempo * velocidad;
    float hebras = anillos(r * 34.0, a + t * 0.55, 7.0) * 0.45 + anillos(r * 15.0 + 9.0, a + t * 0.36, 11.0) * 0.35 + anillos(r * 70.0, a + t * 0.8, 5.0) * 0.20;
    float banda = bandas[int(clamp(r * 16.0, 0.0, 15.0))];
    float luz = smoothstep(0.0, 0.07, r) * pow(1.0 - r, 1.5) * (0.30 + 1.9 * hebras * hebras) * (1.15 + 0.7 * graves + 1.1 * banda);
    vec3 tono = mix(vec3(1.0, 0.93, 0.80), mix(caliente, borde, smoothstep(0.25, 0.95, r)), smoothstep(0.0, 0.30, r));
    return tono * luz * 1.6;
}

vec4 efecto(vec2 uv) {
    vec2 p = vec2((uv.x - 0.5) * tamano.x / tamano.y, uv.y - 0.5);
    float g = -0.16; p = mat2(cos(g), -sin(g), sin(g), cos(g)) * p;
    float R = tamano_hoyo * (1.0 + 0.015 * golpe), r = length(p), a = atan(p.y, p.x);
    // El cielo de atrás se curva cerca del agujero.
    vec2 q = p * (1.0 - 1.35 * R * R / max(r * r, R * R * 0.9));
    float giro = tiempo * velocidad * 0.006; q = mat2(cos(giro), -sin(giro), sin(giro), cos(giro)) * q;
    float nube = suave(q * 2.6 + 4.0) * 0.55 + suave(q * 6.0) * 0.30 + suave(q * 14.0) * 0.15;
    vec3 c = nebulosa * (0.12 + 1.5 * nube * nube) + borde * 0.16 * pow(suave(q * 3.2 + 20.0), 3.0);
    for (int i = 0; i < 2; i++) {
        vec2 e = q * (38.0 + 34.0 * float(i)) + 50.0, id = floor(e);
        float s = azar2(id + float(i) * 9.0);
        vec2 lugar = fract(e) - 0.25 - 0.5 * vec2(azar2(id + 3.0), azar2(id + 7.0));
        if (s > 0.80) c += mix(vec3(0.75, 0.85, 1.0), vec3(1.0, 0.86, 0.7), fract(s * 40.0)) * smoothstep(0.03 + 0.5 * (s - 0.80), 0.0, length(lugar)) * (0.6 + 0.4 * sin(tiempo + s * 700.0) + agudos);
    }
    // Un lado viene hacia ti y brilla más.
    float lado = 1.0 - 0.52 * p.x / max(r, 0.001);
    float halo = exp(-max(r - R, 0.0) * 6.5);
    c += (caliente * 0.20 + borde * 0.10) * halo * (0.7 + 0.8 * graves);
    // La parte de atrás del disco se ve doblada por encima y por debajo.
    float arriba = smoothstep(0.35, -0.75, p.y / max(r, 0.001));
    float grueso = R * mix(0.34, 1.05, arriba);
    c += gas((r - R * 1.05) / grueso, a) * mix(0.50, 0.95, arriba) * lado;
    c *= smoothstep(R * 0.985, R * 1.02, r);
    c += vec3(1.0, 0.86, 0.66) * smoothstep(R * 0.030, 0.0, abs(r - R * 1.035)) * (0.75 + 0.5 * golpe) * (0.6 + 0.4 * lado);
    // El disco de frente: solo la mitad cercana pasa por delante.
    vec2 d = vec2(p.x, p.y / 0.135);
    float rd = length(d);
    float delante = max(smoothstep(-0.004, 0.006, p.y), smoothstep(R * 1.25, R * 1.7, abs(p.x)));
    vec3 disco = gas((rd - R * 1.45) / (R * 3.6), atan(d.y, d.x)) * lado * delante;
    c = c * (1.0 - 0.75 * clamp(disco.r, 0.0, 1.0)) + disco;
    // Al hacer clic se traga algo: destello y onda.
    float t = pulso;
    if (t < 4.0) {
        c += caliente * smoothstep(0.045, 0.0, abs(r - R - t * 0.42)) * exp(-t * 1.5) * 0.9;
        float chorro = smoothstep(0.012 + 0.05 * abs(p.y), 0.0, abs(p.x)) * smoothstep(R * 0.95, R * 1.3, abs(p.y)) * smoothstep(t * 1.4, t * 1.4 - 0.2, abs(p.y));
        c += vec3(0.55, 0.75, 1.0) * chorro * exp(-t * 1.2) * 1.1;
    }
    return vec4(1.0 - exp(-c * 1.35), 1.0);
}
