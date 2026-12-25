uniform vec3 color1;    // color = 1.00 0.55 0.75 Color 1
uniform vec3 color2;    // color = 0.45 0.65 1.00 Color 2
uniform float radio;    // 0.1..0.4 = 0.24 Radio
uniform float cantidad; // 24..180 = 96 Cantidad de rayos
uniform float vuelta;   // -2..2 = 0.3 Giro

vec4 efecto(vec2 uv) {
    vec2 p = (uv - 0.5) * tamano / min(tamano.x, tamano.y);
    float d = length(p), a = atan(p.y, p.x) / 6.28318 + 0.5 + tiempo * vuelta * 0.03;
    float n = floor(cantidad), i = floor(fract(a) * n);
    // Ida y vuelta por las bandas, para que el círculo cierre sin salto.
    float x = abs(i / n * 2.0 - 1.0) * 15.0;
    int b = int(x);
    float v = mix(bandas[b], bandas[min(b + 1, 15)], fract(x));
    float r = radio * (1.0 + 0.07 * golpe);
    float largo = 0.006 + 0.17 * v;
    float lado = abs(fract(a * n) - 0.5) * 6.28318 * d / n;
    float grosor = 3.14159 * r / n * 0.55;
    float rayo = smoothstep(grosor + 0.0015, grosor - 0.0015, lado) * smoothstep(r - 0.002, r, d) * smoothstep(r + largo + 0.002, r + largo, d);
    float aro = smoothstep(0.004, 0.0, abs(d - r + 0.012));
    float brillo = 0.22 * graves * exp(-abs(d - r) * 16.0);
    return vec4(mix(color1, color2, 0.5 + 0.5 * sin(a * 6.28318 * 2.0)), max(max(rayo, aro * 0.8), brillo));
}
