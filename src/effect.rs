//! Effects: drawings made with GLSL code. Their controls are declared in the same file and the editor shows them on its own:
//!
//! ```glsl
//! uniform float speed; // 0..3 = 1 Speed
//! uniform vec3 tint;   // color = 0.2 0.9 0.6 Color
//! vec4 effect(vec2 uv) { return vec4(tint, uv.y); }
//! ```

/// What the engine gives every effect. `effect` returns color and opacity; `uv` goes from 0 to 1 starting at the top left.
const HEAD: &str = "
precision highp float;
uniform float time;        // seconds
uniform vec2 size;         // width and height in pixels of the canvas
uniform float bass, mids, treble, volume, beat; // the music, from 0 to 1
uniform float bands[16];   // from low to high, from 0 to 1
uniform float since;       // seconds since its event
uniform vec4 u_color;
uniform float u_add;
in vec2 uv;
out vec4 u_out;
#line 1
";
const TAIL: &str = "
void main() {
    vec4 c = clamp(effect(uv), 0.0, 1.0);
    c.a *= u_color.a;
    u_out = vec4(c.rgb * u_color.rgb * c.a, c.a * (1.0 - u_add));
}";

/// These came later: an effect that already had a control with that name keeps its own.
const NEWER: [(&str, &str); 3] = [
    ("mouse", "uniform vec2 mouse; // where the mouse is, like uv; in the center when it is somewhere else\n"),
    ("touch", "uniform vec2 touch; // where its event was clicked\n"),
    ("hour", "uniform float hour; // the local time, from 0 to 24\n"),
];

/// The image of the layer, and the one that tells its parts apart. Only for the code that asks for them.
const PICTURES: [(&str, &str); 2] = [
    ("picture", "uniform highp sampler2DArray u_picture;\nvec4 picture(vec2 uv) { return texture(u_picture, vec3(uv, 0.0)); }\n"),
    ("mask", "uniform highp sampler2DArray u_mask;\nvec4 mask(vec2 uv) { return texture(u_mask, vec3(uv, 0.0)); }\n"),
];

/// Whether this code uses that image, and it is not a function of its own.
fn asks_for(source: &str, name: &str) -> bool {
    source.contains(&format!("{name}(")) && !source.contains(&format!(" {name}(vec2")) && !source.contains(&format!(" {name}(float"))
}

/// To start a new one from the editor.
pub const TEMPLATE: &str = "// My effect. Changes show up right away.
// Every “uniform” with its comment appears as a control in the editor.
// Available: time, size, bass, mids, treble, volume, beat, bands[16], since, mouse, touch, hour.
uniform float speed; // 0..3 = 1 Speed
uniform float waves; // 1..20 = 6 Number of waves
uniform vec3 tint;   // color = 0.55 0.45 1.0 Color

vec4 effect(vec2 uv) {
    float y = 0.5 + 0.12 * sin(uv.x * waves + time * speed) * (0.4 + bass);
    float glow = 0.02 / (abs(uv.y - y) + 0.01);
    return vec4(tint, glow * 0.6);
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
    /// A number, or red, green and blue.
    pub default: Vec<f32>,
}

/// An effect with the values the person chose.
pub struct Effect {
    pub name: String,
    pub source: String,
    pub values: Vec<(String, Vec<f32>)>,
    pub since: f32,
    /// Where on the wallpaper its event was clicked.
    pub touch: [f32; 2],
    /// Its image and its mask, in `Scene::assets`.
    pub pictures: [Option<usize>; 2],
}

/// Until 0.1.0 the code of an effect was written in Spanish. Those keep working.
const OLD: [(&str, &str); 10] = [
    ("time;", "tiempo;"), ("size;", "tamano;"), ("bass,", "graves,"), ("mids,", "medios,"), ("treble,", "agudos,"),
    ("volume,", "volumen,"), ("beat;", "golpe;"), ("bands[", "bandas["), ("since;", "pulso;"), ("effect(", "efecto("),
];

/// The name a uniform has in this code.
pub fn uniform(source: &str, name: &'static str) -> &'static str {
    let old = || OLD.iter().find_map(|(new, old)| (new.trim_end_matches([';', ',', '[']) == name).then(|| old.trim_end_matches([';', ',', '['])));
    if is_old(source) { old().unwrap_or(name) } else { name }
}

fn is_old(source: &str) -> bool {
    source.contains("vec4 efecto(")
}

pub fn shader(source: &str, version: &str) -> String {
    let (mut head, mut tail) = (HEAD.to_string(), TAIL.to_string());
    if is_old(source) {
        for (new, old) in OLD {
            (head, tail) = (head.replace(new, old), tail.replace(new, old));
        }
    }
    let own = params(source).unwrap_or_default();
    for (_, line) in NEWER.iter().filter(|(name, _)| own.iter().all(|p| p.name != *name)) {
        head = head.replace("#line 1", &format!("{line}#line 1"));
    }
    for (_, code) in PICTURES.iter().filter(|(name, _)| asks_for(source, name)) {
        head = head.replace("#line 1", &format!("{code}#line 1"));
    }
    format!("#version {version}{head}{source}{tail}")
}

/// The controls an effect declares. A `uniform` without a comment is an error: nobody could change it.
pub fn params(source: &str) -> Result<Vec<Param>, String> {
    let mut all = Vec::new();
    for (n, line) in source.lines().enumerate() {
        let Some(rest) = line.trim().strip_prefix("uniform ") else { continue };
        all.push(param(rest).ok_or_else(|| {
            tr!("line {0}: write the control like this: “uniform float name; // 0..10 = 5 Title” or “uniform vec3 name; // color = 1 0.5 0 Title”", n + 1)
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
    fn old_effects_get_their_old_names() {
        let old = "vec4 efecto(vec2 uv) { return vec4(tiempo); }";
        let code = shader(old, "300 es");
        for name in ["float tiempo;", "vec2 tamano;", "graves, medios, agudos, volumen, golpe;", "bandas[16]", "float pulso;", "clamp(efecto(uv)"] {
            assert!(code.contains(name), "{name}: {code}");
        }
        assert_eq!((uniform(old, "size"), uniform(old, "bands"), uniform(TEMPLATE, "size")), ("tamano", "bandas", "size"));
        assert!(shader(TEMPLATE, "300 es").contains("float time;"));
    }

    /// Two neighbor cells must get the same number for the corner they share. The `floor` stops the graphics card from
    /// folding `i + 1` into the sum inside the noise: some round it another way, and mountains came out cut.
    #[test]
    fn noise_has_no_seams() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut seen = 0;
        for folder in ["wallpapers", "gallery", "pieces"].iter().flat_map(|d| std::fs::read_dir(root.join(d)).unwrap().flatten()) {
            for file in std::fs::read_dir(folder.path()).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "glsl")) {
                let code = std::fs::read_to_string(file.path()).unwrap().replace(' ', "");
                for wrong in ["(i+1.0)", "(k+1.0)", "(i+vec2(", "vec2(i.x+1.0"] {
                    assert!(!["hash", "random", "random2"].iter().any(|f| code.contains(&format!("{f}{wrong}")) || code.contains(&format!("{f}({wrong}"))), "{}: {wrong}", file.path().display());
                }
                seen += 1;
            }
        }
        assert!(seen > 20, "{seen}");
    }

    #[test]
    fn own_controls_win_over_newer_names() {
        let code = shader("uniform float hour; // 0..24 = 9 Hour\nvec4 effect(vec2 uv) { return vec4(hour); }", "300 es");
        assert!(code.matches("uniform float hour;").count() == 1 && code.contains("uniform vec2 mouse;"), "{code}");
    }

    #[test]
    fn pictures_only_for_who_asks() {
        let code = shader("vec4 effect(vec2 uv) { return picture(uv); }", "300 es");
        assert!(code.contains("u_picture;") && !code.contains("u_mask;"), "{code}");
        assert!(!shader("float mask(vec2 p) { return p.x; }\nvec4 effect(vec2 uv) { return vec4(mask(uv)); }", "300 es").contains("u_mask;"));
    }

    #[test]
    fn reads_the_controls_in_the_code() {
        let all = params("// hi\nuniform float v; // 0..3 = 1 Spin speed\n  uniform vec3 c;//color=1 0.5 0\nfloat x;").unwrap();
        assert_eq!(all[0], Param { name: "v".into(), label: "Spin speed".into(), control: Control::Number { min: 0., max: 3. }, default: vec![1.] });
        assert_eq!((all[1].label.as_str(), &all[1].control, all[1].default.as_slice()), ("c", &Control::Color, [1., 0.5, 0.].as_slice()));
        assert_eq!(params(TEMPLATE).unwrap().len(), 3);
        for bad in ["uniform float v;", "uniform float v; // 3..0 = 1", "uniform vec3 c; // color = 1 0", "uniform vec2 c; // 0..1 = 1", "uniform float v; // 0..1 = nan"] {
            assert!(params(bad).unwrap_err().contains("line 1"), "{bad}");
        }
    }
}
