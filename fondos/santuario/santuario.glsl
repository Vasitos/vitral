uniform vec3 noche;      // color = 0.10 0.08 0.26 Cielo, arriba
uniform vec3 ocaso;      // color = 0.95 0.42 0.50 Cielo, abajo
uniform vec3 luna;       // color = 1.00 0.90 0.78 Luna
uniform vec3 madera;     // color = 0.86 0.17 0.14 Torii
uniform vec3 farol;      // color = 1.00 0.62 0.25 Farolitos

const float AGUA = 0.70;
float azar(float n) { return fract(sin(n * 91.17) * 43758.5453); }
float azar2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float suave(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(azar2(i), azar2(i + vec2(1, 0)), f.x), mix(azar2(i + vec2(0, 1)), azar2(i + 1.0), f.x), f.y);
}
float caja(vec2 p, vec2 m) { vec2 d = abs(p) - m; return max(d.x, d.y); }

vec3 escena(vec2 p) {
    vec3 c = mix(noche, ocaso, pow(smoothstep(0.0, AGUA, p.y), 1.7));
    vec2 e = floor(p * 80.0); float s = azar2(e);
    if (s > 0.93) c += vec3(1.0, 0.95, 0.9) * smoothstep(0.02 + (s - 0.93), 0.0, length(fract(p * 80.0) - 0.5)) * smoothstep(0.42, 0.0, p.y) * (0.6 + 0.4 * sin(tiempo * 1.3 + s * 800.0) + agudos);
    // La luna, enorme, detrás del torii.
    vec2 l = p - vec2(0.0, 0.375); float d = length(l), R = 0.225;
    float manchas = suave(l * 13.0 + 5.0) * 0.6 + suave(l * 27.0) * 0.4;
    c += luna * 0.34 * exp(-max(d - R, 0.0) * 6.0) * (0.75 + 0.7 * graves);
    c = mix(c, luna * (0.86 + 0.16 * smoothstep(0.35, 0.65, manchas)), smoothstep(R, R - 0.003, d));
    // Nubes finas que la cruzan.
    float nube = suave(vec2(p.x * 2.6 - tiempo * 0.012, p.y * 22.0)) * 0.6 + suave(vec2(p.x * 6.0 - tiempo * 0.02, p.y * 44.0)) * 0.4;
    c = mix(c, mix(noche, ocaso, 0.62) * 1.05, smoothstep(0.56, 0.86, nube) * smoothstep(0.12, 0.36, p.y) * 0.62);
    // Cerros con bruma.
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        float cima = AGUA - (0.155 - 0.045 * n) * (0.35 + 0.65 * suave(vec2(p.x * (1.7 + n) + n * 9.0 + 3.0, n))) - 0.006 * suave(vec2(p.x * 60.0, n)) * n;
        vec3 cerro = mix(mix(noche, ocaso, 0.55), noche * 0.75, (n + 1.0) / 3.0);
        cerro = mix(cerro, ocaso * 0.85, smoothstep(cima, AGUA + 0.02, p.y) * (0.65 - 0.15 * n));
        c = mix(c, cerro, smoothstep(cima, cima + 0.0025, p.y));
    }
    return c;
}
// El torii, con los pies en el agua. Negativo adentro.
float torii(vec2 p) {
    float x = abs(p.x), y = p.y;
    float curva = 0.050 * pow(x / 0.36, 2.4);
    float d = caja(vec2(x - 0.205 - (y - 0.70) * 0.045, y - 0.53), vec2(0.0165, 0.230));
    d = min(d, caja(vec2(x, y - 0.292 + curva), vec2(0.335 + (0.292 - y) * 0.35, 0.0165)));
    d = min(d, caja(vec2(x, y - 0.322 + curva * 0.85), vec2(0.300, 0.0125)));
    d = min(d, caja(vec2(x, y - 0.408), vec2(0.262, 0.0135)));
    d = min(d, caja(vec2(x, y - 0.365), vec2(0.0165, 0.040)));
    d = min(d, caja(vec2(x - 0.198, y - 0.735), vec2(0.026, 0.028)));
    return d;
}
vec3 conTorii(vec3 c, vec2 p) {
    float d = torii(p);
    vec3 m = madera * (0.34 + 0.22 * smoothstep(0.75, 0.25, p.y)) + farol * 0.16 * smoothstep(0.50, 0.72, p.y) * (0.7 + graves);
    m *= 0.88 + 0.16 * suave(vec2(p.x * 160.0, p.y * 14.0));
    if (p.y < 0.310 - 0.050 * pow(abs(p.x) / 0.36, 2.4)) m = noche * 0.42;
    if (abs(p.x) > 0.16 && p.y > 0.700) m = noche * 0.5;
    m += luna * 0.55 * smoothstep(0.0045, 0.0, -d) * smoothstep(0.75, 0.35, p.y);
    // Placa del centro.
    if (caja(vec2(p.x, p.y - 0.365), vec2(0.0135, 0.026)) < 0.0) m = mix(farol * 0.95, noche * 0.4, step(0.0095, abs(p.x)));
    return mix(c, m, smoothstep(0.0012, -0.0008, d));
}

vec4 efecto(vec2 uv) {
    vec2 p = vec2((uv.x - 0.5) * tamano.x / tamano.y, uv.y);
    vec3 c;
    float h = p.y - AGUA;
    if (h < 0.0) c = conTorii(escena(p), p);
    else {
        float onda = suave(vec2(p.x * 6.0 + tiempo * 0.10, h * 60.0 / (0.25 + 3.0 * h) - tiempo * 0.55)) - 0.5;
        float mueve = onda * (0.004 + 0.085 * h) * (1.0 + graves);
        vec2 q = vec2(p.x + mueve, AGUA - h * 1.45 - onda * 0.06 * smoothstep(0.0, 0.1, h));
        c = conTorii(escena(q), vec2(q.x, AGUA + 0.03 - (h - 0.03) * 1.45)) * (0.80 - 0.75 * h) + noche * 0.12;
        // El camino de luna.
        c += luna * 0.22 * smoothstep(0.25, 0.0, abs(p.x + mueve * 3.0)) * smoothstep(0.15, 0.42, onda + 0.1);
        if (h < 0.063) c = conTorii(c, p);
    }
    // Farolitos en el agua: cada uno sigue una banda, y todos el clic.
    float clic = exp(-pulso * 0.8);
    for (int i = 0; i < 9; i++) {
        float n = float(i), cerca = n / 8.0;
        float x = mod(azar(n + 1.0) * 2.4 + n * 0.77 + tiempo * 0.0045 * (0.6 + cerca), 2.4) - 1.2;
        float y = mix(0.735, 0.955, cerca) + 0.003 * sin(tiempo * 0.9 + n * 2.0), k = mix(0.42, 1.25, cerca);
        float luz = 0.62 + 0.85 * bandas[int(mod(n * 3.0, 14.0))] + 0.9 * clic + 0.06 * sin(tiempo * 7.0 + n * 5.0);
        vec2 q = (p - vec2(x, y)) / k;
        if (abs(q.x) > 0.17 || abs(q.y) > 0.20) continue;
        float cuerpo = caja(q - vec2(0.0, -0.022), vec2(0.0170 - q.y * 0.08, 0.0230));
        c += farol * 0.30 * luz * exp(-length(q * vec2(1.0, 0.85) + vec2(0.0, 0.02)) * 24.0);
        // Su reflejo.
        float bajo = q.y - 0.008, tiembla = 0.004 * sin(q.y * 300.0 - tiempo * 3.0 + n);
        if (bajo > 0.0) c += farol * 0.62 * luz * smoothstep(0.019, 0.006, abs(q.x + tiembla)) * exp(-bajo * 26.0) * (0.6 + 0.4 * sin(q.y * 420.0 - tiempo * 4.0));
        vec3 papel = mix(farol, vec3(1.0, 0.93, 0.72), smoothstep(0.024, 0.0, length(q - vec2(0.0, -0.018)))) * (0.55 + 0.45 * luz);
        papel *= 1.0 - 0.45 * smoothstep(0.0020, 0.0008, abs(cuerpo + 0.002)) - 0.22 * smoothstep(0.0012, 0.0, abs(q.x));
        c = mix(c, papel, smoothstep(0.0008, -0.0008, cuerpo));
        c = mix(c, noche * 0.30, smoothstep(0.001, -0.0005, caja(q - vec2(0.0, 0.0035), vec2(0.0225, 0.0035))));
    }
    return vec4(c, 1.0);
}
