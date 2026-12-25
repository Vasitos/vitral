uniform vec3 color1;    // color = 0.40 0.75 1.00 Color de abajo
uniform vec3 color2;    // color = 0.95 0.45 0.90 Color de arriba
uniform float cantidad; // 8..64 = 32 Cantidad de barras
uniform float espacio;  // 0..0.8 = 0.35 Separación
uniform float reflejo;  // 0..0.5 = 0.2 Reflejo

float banda(float x) {
    float n = clamp(x, 0.0, 1.0) * 15.0;
    int i = int(n);
    return mix(bandas[i], bandas[min(i + 1, 15)], fract(n));
}

vec4 efecto(vec2 uv) {
    float n = floor(cantidad), i = floor(uv.x * n), suelo = 1.0 - reflejo;
    float alto = max(banda(i / (n - 1.0)), 0.015) * suelo;
    float ancho = 1.0 - espacio;
    float x = abs(fract(uv.x * n) - 0.5) * 2.0;
    float borde = fwidth(uv.x * n) * 2.0;
    float dentro = smoothstep(ancho + borde, ancho - borde, x);
    float y = suelo - uv.y;
    vec3 c = mix(color1, color2, clamp(abs(y) / suelo, 0.0, 1.0));
    if (y >= 0.0) return vec4(c, dentro * step(y, alto) * 0.95);
    return vec4(c, dentro * step(-y, alto * 0.6) * 0.3 * (1.0 + y / max(reflejo, 0.001)));
}
