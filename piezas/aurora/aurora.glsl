uniform vec3 color1;     // color = 0.20 0.95 0.62 Color de abajo
uniform vec3 color2;     // color = 0.50 0.30 1.00 Color de arriba
uniform vec3 cielo;      // color = 0.02 0.03 0.10 Color del cielo
uniform float opacidad;  // 0..1 = 1 Opacidad del cielo
uniform float velocidad; // 0..3 = 1 Velocidad
uniform float altura;    // 0.1..0.9 = 0.55 Altura

float azar(float n) { return fract(sin(n * 91.17) * 43758.5); }
float suave(float x) { float i = floor(x), f = fract(x); return mix(azar(i), azar(i + 1.0), f * f * (3.0 - 2.0 * f)); }

vec4 efecto(vec2 uv) {
    float t = tiempo * velocidad * 0.12;
    vec3 luz = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        float n = float(i);
        float x = uv.x * (2.2 + n * 0.9) + n * 7.3 + t * (0.7 + n * 0.25);
        float pie = altura + 0.17 * (suave(x) - 0.5) + 0.06 * sin(x * 2.0 + t * 3.0) + n * 0.045;
        float d = pie - uv.y;
        // Nace de golpe abajo y se va apagando hacia arriba, con hebras.
        float cortina = smoothstep(-0.015, 0.03, d) * exp(-max(d, 0.0) * (6.5 - 2.5 * graves));
        float hebras = 0.55 + 0.45 * suave(uv.x * 70.0 + n * 40.0 + t * 9.0 + 6.0 * suave(x * 3.0));
        luz += mix(color1, color2, clamp(d * 3.2 + n * 0.1, 0.0, 1.0)) * cortina * hebras * (0.36 + 0.22 * volumen);
    }
    float a = clamp(max(luz.r, max(luz.g, luz.b)), 0.0, 1.0);
    vec3 fondo = cielo * (0.6 + 0.9 * uv.y);
    float todo = max(a, opacidad);
    return vec4((fondo * opacidad * (1.0 - a) + luz) / max(todo, 0.001), todo);
}
