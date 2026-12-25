//! Efectos: dibujos hechos con código GLSL. Sus controles se declaran en el mismo archivo y el editor los muestra solos:
//!
//! ```glsl
//! uniform float velocidad; // 0..3 = 1 Velocidad
//! uniform vec3 tinte;      // color = 0.2 0.9 0.6 Color
//! vec4 efecto(vec2 uv) { return vec4(tinte, uv.y); }
//! ```

/// Lo que el motor le da a cada efecto. `efecto` devuelve color y opacidad; `uv` va de 0 a 1 desde arriba a la izquierda.
const HEAD: &str = "
precision highp float;
uniform float tiempo;      // segundos
uniform vec2 tamano;       // ancho y alto en píxeles del lienzo
uniform float graves, medios, agudos, volumen, golpe; // la música, de 0 a 1
uniform float bandas[16];  // de grave a aguda, de 0 a 1
uniform float pulso;       // segundos desde su evento
uniform vec4 u_color;
uniform float u_add;
in vec2 uv;
out vec4 u_out;
#line 1
";
const TAIL: &str = "
void main() {
    vec4 c = clamp(efecto(uv), 0.0, 1.0);
    c.a *= u_color.a;
    u_out = vec4(c.rgb * u_color.rgb * c.a, c.a * (1.0 - u_add));
}";

/// Para empezar uno nuevo desde el editor.
pub const PLANTILLA: &str = "// Mi efecto. Los cambios se ven al momento.
// Cada «uniform» con su comentario aparece como un control en el editor.
// Disponibles: tiempo, tamano, graves, medios, agudos, volumen, golpe, bandas[16], pulso.
uniform float velocidad; // 0..3 = 1 Velocidad
uniform float ondas;     // 1..20 = 6 Cantidad de ondas
uniform vec3 tinte;      // color = 0.55 0.45 1.0 Color

vec4 efecto(vec2 uv) {
    float y = 0.5 + 0.12 * sin(uv.x * ondas + tiempo * velocidad) * (0.4 + graves);
    float brillo = 0.02 / (abs(uv.y - y) + 0.01);
    return vec4(tinte, brillo * 0.6);
}
";

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Number { min: f32, max: f32 },
    Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub label: String,
    pub control: Control,
    /// Un número, o rojo, verde y azul.
    pub default: Vec<f32>,
}

/// Un efecto ya con los valores que eligió la persona.
pub struct Effect {
    pub name: String,
    pub source: String,
    pub values: Vec<(String, Vec<f32>)>,
    pub since: f32,
}

pub fn shader(source: &str, version: &str) -> String {
    format!("#version {version}{HEAD}{source}{TAIL}")
}

/// Los controles que declara un efecto. Un `uniform` sin comentario es un error: nadie podría cambiarlo.
pub fn params(source: &str) -> Result<Vec<Param>, String> {
    let mut all = Vec::new();
    for (n, line) in source.lines().enumerate() {
        let Some(rest) = line.trim().strip_prefix("uniform ") else { continue };
        all.push(param(rest).ok_or_else(|| {
            format!("línea {}: escribe el control así: «uniform float nombre; // 0..10 = 5 Título» o «uniform vec3 nombre; // color = 1 0.5 0 Título»", n + 1)
        })?);
    }
    Ok(all)
}

fn param(rest: &str) -> Option<Param> {
    let (code, note) = rest.split_once("//")?;
    let (kind, name) = code.trim().strip_suffix(';')?.split_once(' ')?;
    let (range, rest) = note.split_once('=')?;
    let (control, count) = match (kind, range.trim()) {
        ("float", range) => {
            let (min, max) = range.split_once("..")?;
            (Control::Number { min: min.trim().parse().ok()?, max: max.trim().parse().ok()? }, 1)
        }
        ("vec3", "color") => (Control::Color, 3),
        _ => return None,
    };
    let mut words = rest.split_whitespace();
    let default = words.by_ref().take(count).map(|v| v.parse::<f32>().ok().filter(|v| v.is_finite())).collect::<Option<Vec<_>>>()?;
    let label = words.collect::<Vec<_>>().join(" ");
    let name = name.trim().to_string();
    let valid = default.len() == count && !name.is_empty() && !matches!(control, Control::Number { min, max } if !(min < max));
    valid.then(|| Param { label: if label.is_empty() { name.clone() } else { label }, name, control, default })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_los_controles_del_codigo() {
        let all = params("// hola\nuniform float v; // 0..3 = 1 Velocidad de giro\n  uniform vec3 c;//color=1 0.5 0\nfloat x;").unwrap();
        assert_eq!(all[0], Param { name: "v".into(), label: "Velocidad de giro".into(), control: Control::Number { min: 0., max: 3. }, default: vec![1.] });
        assert_eq!((all[1].label.as_str(), &all[1].control, all[1].default.as_slice()), ("c", &Control::Color, [1., 0.5, 0.].as_slice()));
        assert_eq!(params(PLANTILLA).unwrap().len(), 3);
        for bad in ["uniform float v;", "uniform float v; // 3..0 = 1", "uniform vec3 c; // color = 1 0", "uniform vec2 c; // 0..1 = 1", "uniform float v; // 0..1 = nan"] {
            assert!(params(bad).unwrap_err().contains("línea 1"), "{bad}");
        }
    }
}
