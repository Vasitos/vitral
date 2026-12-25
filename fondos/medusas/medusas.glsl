uniform vec3 agua;       // color = 0.02 0.16 0.34 Agua
uniform vec3 color1;     // color = 0.35 0.85 1.00 Medusas, un color
uniform vec3 color2;     // color = 1.00 0.42 0.85 Medusas, otro color
uniform float velocidad; // 0..3 = 1 Velocidad

float azar(float n) { return fract(sin(n * 91.17) * 43758.5453); }
float azar2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float suave(float x) { float i = floor(x), f = fract(x); return mix(azar(i), azar(i + 1.0), f * f * (3.0 - 2.0 * f)); }

// `p` en radios de la medusa; devuelve su luz sin color y cuánto tapa.
vec2 medusa(vec2 p, float n, float t, float fuerza) {
    // Se cierra rápido y se abre despacio.
    float fase = fract(t * 0.42 + azar(n)), late = smoothstep(0.0, 0.18, fase) * smoothstep(1.0, 0.18, fase);
    float ancho = 1.0 - 0.20 * late, alto = 0.82 + 0.16 * late;
    vec2 b = vec2(p.x / ancho, p.y / alto);
    float r = length(b), luz = 0.0, cuerpo = 0.0;
    float falda = 0.16 + 0.05 * sin(b.x * 16.0 + t * 1.5);
    if (b.y < falda) {
        float dentro = smoothstep(1.0, 0.97, r);
        float nervios = pow(0.5 + 0.5 * cos(atan(b.x, -b.y + 0.35) * 18.0), 5.0) * smoothstep(0.25, 0.9, r);
        luz += dentro * (0.13 + 0.75 * pow(r, 7.0) + 0.25 * nervios + 0.50 * smoothstep(0.10, 0.0, falda - b.y));
        // Los órganos, que brillan con su banda.
        for (int k = 0; k < 4; k++) luz += dentro * (0.45 + 1.1 * fuerza) * smoothstep(0.17, 0.10, length(b - vec2((float(k) - 1.5) * 0.27, -0.36 + 0.09 * abs(float(k) - 1.5))));
        cuerpo = dentro * 0.72;
    }
    if (p.y > 0.0 && p.y < 5.2 && abs(p.x) < 1.6) {
        // Tentáculos finos por fuera y brazos con volantes al medio.
        for (int k = 0; k < 9; k++) {
            float u = (float(k) - 4.0) / 4.0, s = azar(n * 7.0 + float(k));
            float x = u * ancho * 0.86 * (1.0 - 0.07 * p.y) + 0.17 * p.y * sin(p.y * (1.1 + 0.5 * s) - t * 1.3 + s * 6.0) * 0.55;
            float largo = 2.6 + 2.4 * s;
            luz += 0.42 * smoothstep(0.030, 0.0, abs(p.x - x)) * smoothstep(largo, 0.0, p.y) * smoothstep(0.02, 0.16, p.y);
        }
        for (int k = 0; k < 3; k++) {
            float u = float(k) - 1.0;
            float x = u * 0.20 + 0.13 * sin(p.y * 1.7 - t * 1.6 + u * 2.0) * min(p.y, 1.6);
            float g = (0.10 + 0.045 * sin(p.y * 17.0 - t * 2.0 + u * 3.0)) * smoothstep(3.2, 0.3, p.y);
            luz += 0.36 * smoothstep(g, g * 0.25, abs(p.x - x)) * smoothstep(3.0, 0.0, p.y);
        }
    }
    return vec2(luz + 0.16 * exp(-max(r - 0.6, 0.0) * 2.1) * (0.6 + fuerza), cuerpo);
}

vec4 efecto(vec2 uv) {
    float ancho = tamano.x / tamano.y, t = tiempo * velocidad;
    vec2 p = vec2(uv.x * ancho, uv.y);
    vec3 c = mix(agua * 1.9 + vec3(0.0, 0.07, 0.09), agua * 0.22, smoothstep(-0.1, 0.95, uv.y));
    // Rayos de sol desde arriba.
    float a = (p.x - ancho * 0.62) / (uv.y + 0.55);
    float rayos = suave(a * 9.0 + t * 0.10) * suave(a * 21.0 - t * 0.16);
    c += vec3(0.25, 0.65, 0.75) * rayos * smoothstep(0.85, 0.0, uv.y) * (0.42 + 0.3 * volumen);
    // Plancton.
    for (int i = 0; i < 2; i++) {
        vec2 q = p * (24.0 + 17.0 * float(i)) + vec2(sin(t * 0.15) * 2.0, t * (0.25 + 0.2 * float(i))), id = floor(q);
        float s = azar2(id);
        if (s > 0.70) c += color1 * 0.42 * smoothstep(0.02 + 0.22 * (s - 0.70), 0.0, length(fract(q) - 0.25 - 0.5 * vec2(azar2(id + 2.0), azar2(id + 5.0)))) * (0.5 + 0.5 * sin(t + s * 90.0) + agudos);
    }
    float susto = exp(-pulso * 0.9);
    // De la más lejana a la más cercana.
    for (int i = 0; i < 9; i++) {
        float n = float(i), cerca = n / 8.0;
        float radio = mix(0.030, 0.118, cerca * cerca * 0.6 + cerca * 0.4);
        float sube = fract(0.30 + n * 0.381 + t * (0.0045 + 0.0035 * azar(n)));
        vec2 centro = vec2(ancho * (0.09 + 0.82 * fract(n * 0.618 + 0.12)) + 0.05 * sin(t * 0.13 + n * 2.0), 1.16 - 1.62 * sube);
        float inclina = 0.22 * sin(t * 0.17 + n * 1.7);
        vec2 q = mat2(cos(inclina), -sin(inclina), sin(inclina), cos(inclina)) * (p - centro) / radio;
        if (abs(q.x) > 3.2 || q.y < -3.0 || q.y > 5.4) continue;
        float fuerza = bandas[int(mod(n * 2.0 + 1.0, 14.0))] + 1.3 * susto;
        vec2 m = medusa(q, n, t * (1.0 + 0.3 * susto), fuerza);
        vec3 tono = mix(color1, color2, smoothstep(0.25, 0.75, azar(n + 11.0)));
        c = c * (1.0 - m.y * 0.45) + tono * m.x * mix(0.30, 0.92, cerca) * (0.8 + 0.6 * fuerza);
    }
    // Fondo del mar con algas.
    float suelo = 0.955 - 0.05 * suave(p.x * 2.3) - 0.018 * suave(p.x * 9.0);
    for (int k = -1; k <= 1; k++) {
        float i = floor(p.x / 0.030) + float(k), r = azar(i);
        float h = 0.05 + 0.15 * r * r, y = (suelo + 0.02 - uv.y) / h;
        if (y < 0.0 || y > 1.0 || r < 0.35) continue;
        float x = (i + 0.5) * 0.030 + 0.020 * y * sin(t * 0.8 + i + y * 3.0);
        float hoja = smoothstep(0.0045 * (1.0 - y * 0.8), 0.0015 * (1.0 - y), abs(p.x - x));
        c = mix(c, agua * 0.16 + mix(color1, color2, r) * smoothstep(0.70, 1.0, y) * (0.35 + bandas[int(r * 12.0)]), hoja);
    }
    c = mix(c, agua * 0.10, smoothstep(suelo, suelo + 0.004, uv.y));
    return vec4(c, 1.0);
}
