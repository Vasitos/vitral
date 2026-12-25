uniform vec3 cielo;      // color = 0.05 0.04 0.16 Cielo
uniform vec3 bruma;      // color = 0.75 0.16 0.52 Bruma
uniform vec3 neon;       // color = 0.20 0.85 1.00 Neón
uniform float trafico;   // 0..3 = 1 Tráfico
uniform float reflejo;   // 0..1 = 0.75 Reflejo en la calle

const float SUELO = 0.80;
float azar(float n) { return fract(sin(n * 127.1) * 43758.5453); }
float azar2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float suave(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(azar2(i), azar2(i + vec2(1, 0)), f.x), mix(azar2(i + vec2(0, 1)), azar2(i + 1.0), f.x), f.y);
}
vec3 letrero(float n) { return n < 0.33 ? neon : n < 0.66 ? vec3(1.0, 0.25, 0.65) : vec3(1.0, 0.70, 0.25); }

vec3 escena(vec2 p) {
    // Dos destellos y ya: un parpadeo rápido puede hacerle daño a alguien fotosensible.
    float rayo = 0.7 * exp(-pulso * 5.0) + (pulso > 0.45 ? exp(-(pulso - 0.45) * 2.6) : 0.0);
    float nube = suave(vec2(p.x * 2.5 + tiempo * 0.02, p.y * 6.0)) * 0.6 + suave(vec2(p.x * 6.0 - tiempo * 0.03, p.y * 14.0)) * 0.4;
    vec3 c = mix(cielo, bruma * 0.75, smoothstep(0.05, SUELO, p.y) * (0.75 + 0.35 * graves));
    c += (bruma * 0.10 + rayo * vec3(0.55, 0.60, 0.95)) * smoothstep(0.35, 0.9, nube) * (1.0 - p.y);
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        float ancho = 0.075 + 0.045 * n;
        float x = p.x / ancho + n * 13.7;
        float cual = floor(x), f = fract(x);
        float r = azar(cual + n * 57.0), r2 = azar(cual * 1.7 + n * 31.0);
        float orilla = 0.04 + 0.10 * r2;
        float alto = (0.50 - 0.115 * n) * (0.45 + 0.55 * r);
        // Algunos terminan en un piso más angosto.
        float techo = SUELO - alto + (abs(f - 0.5) > 0.26 ? 0.035 * step(0.45, r2) : 0.0);
        bool adentro = f > orilla && f < 1.0 - orilla;
        // Antena con su luz roja.
        if (r > 0.62 && abs(f - 0.5) * ancho < 0.0011 && p.y > techo - 0.05) c = cielo * 0.5;
        float faro = length(vec2((f - 0.5) * ancho, p.y - techo + 0.05));
        if (r > 0.62) c += vec3(1.0, 0.12, 0.15) * (smoothstep(0.004, 0.001, faro) + 0.10 * smoothstep(0.022, 0.0, faro)) * step(0.5, fract(tiempo * 0.5 + r2));
        if (!adentro || p.y < techo) continue;
        float cerca = (n + 1.0) / 3.0;
        c = mix(mix(cielo, bruma, 0.42) * 0.8, cielo * 0.38, cerca) + rayo * 0.05;
        c += bruma * 0.22 * smoothstep(SUELO - 0.22, SUELO, p.y) * (1.2 - cerca);
        // Ventanas: la altura encendida de cada edificio es una banda de la música.
        vec2 v = vec2((f - orilla) / (1.0 - 2.0 * orilla) * floor(4.0 + 3.0 * r2 + n), (p.y - techo) / (0.0105 + 0.0035 * n));
        vec2 id = floor(v), g = fract(v);
        float vidrio = smoothstep(0.16, 0.26, g.x) * smoothstep(0.84, 0.74, g.x) * smoothstep(0.22, 0.34, g.y) * smoothstep(0.80, 0.68, g.y);
        float q = azar2(id + cual * 3.1 + n * 17.0);
        float nivel = bandas[int(mod(cual * 5.0 + n * 3.0, 16.0))];
        float sube = step((SUELO - p.y) / alto, nivel * 1.05);
        float prendida = step(0.72, q) * (0.55 + 0.45 * step(0.02, fract(q * 71.0 + tiempo * 0.013)));
        vec3 tono = mix(vec3(1.0, 0.74, 0.42), neon, step(0.93, q));
        c += vidrio * mix(tono * prendida * 0.62, letrero(r2) * (0.35 + 0.65 * q), sube * 0.85) * (0.40 + 0.60 * cerca);
        // Letrero vertical de neón.
        if (i > 0 && r2 > 0.52) {
            vec2 s = vec2((f - 0.5) * ancho - (0.5 - orilla) * ancho * (r > 0.5 ? 0.72 : -0.72), p.y - techo - 0.085);
            vec2 d = abs(s) - vec2(0.0085, 0.058);
            float borde = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
            float vivo = (0.75 + 0.25 * step(0.06, fract(tiempo * 0.21 + r) + 0.4 * step(0.5, fract(tiempo * 11.0)))) * (0.8 + 0.5 * golpe);
            vec3 l = letrero(azar(cual + 5.0 + n));
            if (borde < 0.0) c = l * 0.13;
            float signo = step(0.42, azar2(floor(vec2(s.x * 420.0, s.y * 420.0)) + cual)) * step(abs(s.x), 0.0062) * step(0.22, fract(s.y * 60.0)) * step(abs(s.y), 0.050);
            c += l * vivo * (smoothstep(0.0022, 0.0, abs(borde)) + 0.8 * signo + 0.20 * exp(-max(borde, 0.0) * 75.0));
        }
    }
    // Autos que vuelan entre los edificios.
    for (int i = 0; i < 6; i++) {
        float n = float(i), ida = mod(n, 2.0) * 2.0 - 1.0;
        float x = fract(azar(n + 3.0) + ida * tiempo * trafico * (0.018 + 0.02 * azar(n))) * 2.4 - 0.3;
        vec2 d = p - vec2(x, 0.30 + 0.065 * n + 0.004 * sin(tiempo + n * 2.0));
        float cola = smoothstep(0.075, 0.0, -d.x * ida) * step(0.0, -d.x * ida) * smoothstep(0.0022, 0.0, abs(d.y));
        c += (ida > 0.0 ? vec3(1.0, 0.25, 0.25) : vec3(0.75, 0.9, 1.0)) * (cola * 0.7 + smoothstep(0.0045, 0.001, length(d)) + 0.12 * smoothstep(0.03, 0.0, length(d)));
    }
    return c;
}

vec4 efecto(vec2 uv) {
    vec2 p = vec2(uv.x * tamano.x / tamano.y, uv.y);
    if (p.y < SUELO) return vec4(escena(p), 1.0);
    // La calle mojada: la misma ciudad al revés, estirada y rota por el agua.
    float h = p.y - SUELO;
    float onda = suave(vec2(p.x * 9.0, h * 90.0 / (0.25 + h * 4.0) - tiempo * 1.4)) - 0.5;
    vec2 q = vec2(p.x + onda * (0.006 + 0.10 * h), SUELO - 0.002 - h * 2.6 - onda * 0.05);
    float charco = smoothstep(0.25, 0.75, suave(vec2(p.x * 3.0, h * 26.0)));
    vec3 c = escena(q) * reflejo * mix(0.45, 1.0, charco) * (1.0 - h * 1.8);
    return vec4(c + cielo * 0.35 + neon * 0.10 * exp(-h * 60.0), 1.0);
}
