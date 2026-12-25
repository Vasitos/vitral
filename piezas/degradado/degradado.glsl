uniform vec3 color1;     // color = 0.10 0.07 0.24 Color de arriba
uniform vec3 color2;     // color = 0.42 0.16 0.44 Color del medio
uniform vec3 color3;     // color = 0.95 0.48 0.38 Color de abajo
uniform float velocidad; // 0..3 = 0.6 Velocidad
uniform float ondas;     // 0..1 = 0.35 Ondulación

vec4 efecto(vec2 uv) {
    float t = tiempo * velocidad * 0.3;
    float y = uv.y + ondas * (0.22 * sin(uv.x * 3.1 + t) + 0.13 * sin(uv.x * 5.3 - t * 1.6 + uv.y * 4.0));
    vec3 c = mix(color1, color2, smoothstep(0.0, 0.6, y));
    c = mix(c, color3, smoothstep(0.5, 1.1, y + graves * 0.05));
    // Un grano mínimo evita que se vean franjas.
    return vec4(c + (fract(sin(dot(uv, vec2(1299.0, 7823.0))) * 43758.5) - 0.5) / 128.0, 1.0);
}
