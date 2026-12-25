uniform vec3 color;      // color = 0.60 0.90 1.00 Color
uniform float velocidad; // 0.2..3 = 1 Velocidad
uniform float anillos;   // 1..6 = 3 Anillos

vec4 efecto(vec2 uv) {
    vec2 p = (uv - 0.5) * 2.0 * tamano / min(tamano.x, tamano.y);
    float d = length(p), luz = 0.0;
    for (int i = 0; i < int(anillos); i++) {
        float t = pulso * velocidad - float(i) * 0.16;
        if (t > 0.0) luz += exp(-t * 2.4) * smoothstep(0.05 + t * 0.03, 0.0, abs(d - t * 0.9));
    }
    // En reposo queda un punto, para saber dónde hacer clic.
    luz += (0.35 + 0.15 * sin(tiempo * 2.0)) * smoothstep(0.05, 0.02, d);
    return vec4(color, luz * smoothstep(1.0, 0.85, d));
}
