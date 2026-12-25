uniform vec3 color1;     // color = 0.18 0.95 0.62 Aurora, abajo
uniform vec3 color2;     // color = 0.52 0.28 1.00 Aurora, arriba
uniform vec3 cielo;      // color = 0.03 0.06 0.17 Cielo
uniform float velocidad; // 0..3 = 1 Velocidad

const float ORILLA = 0.655;
float azar(float n) { return fract(sin(n * 91.17) * 43758.5453); }
float azar2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float suave(float x) { float i = floor(x), f = fract(x); return mix(azar(i), azar(i + 1.0), f * f * (3.0 - 2.0 * f)); }
float suave2(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(azar2(i), azar2(i + vec2(1, 0)), f.x), mix(azar2(i + vec2(0, 1)), azar2(i + 1.0), f.x), f.y);
}
// Cordillera con picos: líneas rectas entre alturas al azar, cada vez más finas.
float monte(float x) {
    float h = 0.0, a = 0.55;
    for (int i = 0; i < 6; i++) { float k = floor(x); h += a * mix(azar(k), azar(k + 1.0), fract(x)); x = x * 2.07 + 3.1; a *= 0.48; }
    return h;
}
// Pinos en fila: altura del borde en x.
float pinos(vec2 p, float paso, float alto, float semilla) {
    float d = 0.0;
    for (int k = -1; k <= 1; k++) {
        float i = floor(p.x / paso) + float(k), r = azar(i + semilla);
        float h = alto * (0.45 + 0.55 * r), y = p.y / h;
        float ramas = 0.62 + 0.38 * fract(y * (6.0 + 3.0 * r));
        float ancho = h * 0.21 * (1.0 - y) * ramas;
        d = max(d, step(0.0, y) * step(y, 1.0) * smoothstep(0.0012, -0.0004, abs(p.x - (i + 0.2 + 0.6 * azar(i * 3.0 + semilla)) * paso) - ancho));
    }
    return d;
}

vec3 escena(vec2 p) {
    float t = tiempo * velocidad * 0.10;
    vec3 c = cielo * (0.45 + 1.7 * p.y);
    vec2 e = floor(p * 95.0); vec2 lugar = fract(p * 95.0) - 0.25 - 0.5 * vec2(azar2(e + 3.0), azar2(e + 7.0));
    float r = azar2(e);
    if (r > 0.90) c += vec3(0.85, 0.92, 1.0) * smoothstep(0.02 + 0.13 * (r - 0.9) * 10.0, 0.0, length(lugar)) * (0.6 + 0.4 * sin(tiempo * (1.0 + 20.0 * (r - 0.9)) + r * 900.0) + agudos);
    vec3 luz = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        float n = float(i);
        float x = p.x * (1.15 + n * 0.45) + n * 7.3 + t * (0.7 + n * 0.25);
        float pie = 0.43 + 0.22 * (suave(x) - 0.5) + 0.05 * sin(x * 2.3 + t * 3.0) + n * 0.022;
        float d = pie - p.y;
        float cortina = smoothstep(-0.055, 0.045, d) * exp(-max(d, 0.0) * (7.5 - 2.5 * graves));
        float hebras = 0.45 + 0.55 * suave(p.x * 42.0 + n * 40.0 + t * 9.0 + 7.0 * suave(x * 3.0));
        luz += mix(color1, color2, clamp(d * 3.4 + n * 0.08, 0.0, 1.0)) * cortina * hebras * (0.34 + 0.13 * volumen);
    }
    c += luz;
    float claro = 0.55 + 0.6 * volumen;
    // Montañas lejanas con nieve, y otras más oscuras delante.
    float cima = ORILLA - 0.05 - 0.30 * monte(p.x * 3.3 + 2.0) * (0.55 + 0.45 * smoothstep(0.35, 1.5, abs(p.x - 0.75) * 2.0));
    if (p.y > cima) {
        float ladera = monte(p.x * 3.3 + 2.03) - monte(p.x * 3.3 + 1.97);
        float roca = suave2(vec2(p.x * 60.0 + (p.y - cima) * 70.0 * sign(ladera), p.y * 26.0)) * 0.6 + suave2(p * 130.0) * 0.4;
        float nieve = smoothstep(0.02, -0.02, p.y - cima - 0.055 - 0.075 * roca);
        vec3 piedra = cielo * (0.75 + 0.35 * roca);
        c = mix(piedra, mix(cielo * 2.6, color1 * 0.55 + cielo * 2.4, clamp(0.5 + ladera * 9.0, 0.0, 1.0) * claro), nieve * (0.55 + 0.45 * roca));
        c = mix(c, cielo * 1.5 + color1 * 0.10 * claro, smoothstep(cima, ORILLA, p.y) * 0.75);
    }
    float arbol = pinos(vec2(p.x, ORILLA - p.y), 0.017, 0.055, 3.0);
    c = mix(c, cielo * 0.55, max(arbol, step(ORILLA - 0.010, p.y)));
    return c;
}

vec4 efecto(vec2 uv) {
    vec2 p = vec2(uv.x * tamano.x / tamano.y, uv.y);
    vec3 c;
    if (p.y < ORILLA) c = escena(p);
    else {
        float h = p.y - ORILLA;
        float onda = suave2(vec2(p.x * 7.0 + tiempo * 0.12, h * 70.0 / (0.25 + 3.0 * h) - tiempo * 0.5)) - 0.5;
        c = escena(vec2(p.x + onda * 0.055 * h * (1.0 + 2.0 * graves), ORILLA - h * 1.55 - onda * 0.05 * smoothstep(0.0, 0.1, h)));
        c = c * (0.80 - 0.9 * h) + cielo * 0.25 + color1 * 0.10 * exp(-h * 90.0);
    }
    // Pinos grandes a los lados, que enmarcan sin tapar el centro.
    float lado = abs(uv.x - 0.5) * 2.0;
    float suelo = 1.03 - 0.16 * smoothstep(0.45, 1.0, lado) + 0.012 * suave(p.x * 9.0);
    float marco = pinos(vec2(p.x, suelo + 0.01 - p.y), 0.072, 0.52 * smoothstep(0.50, 0.98, lado) + 0.02, 11.0);
    c = mix(c, cielo * 0.16, max(marco, step(suelo, p.y)));
    return vec4(c, 1.0);
}
