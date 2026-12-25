// Ondas en el agua desde el centro de su área.
uniform vec3 color; // color = 0.55 1.00 0.85 Color

vec4 efecto(vec2 uv) {
    vec2 p = (uv - 0.5) * 2.0;
    float d = length(p), luz = 0.0;
    for (int i = 0; i < 4; i++) {
        float t = pulso - float(i) * 0.28;
        if (t > 0.0) luz += smoothstep(0.035, 0.0, abs(d - t * 0.36)) * exp(-t * 1.1);
    }
    return vec4(color, luz * 0.8 * smoothstep(1.0, 0.7, d));
}
