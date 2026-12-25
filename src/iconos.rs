//! Iconos de `~/Desktop`, dibujados por vitral porque su superficie tapa los del escritorio.
use crate::asset::{Asset, FONTS, escape, render_svg};
use resvg::usvg;
use std::{collections::HashMap, env, fs, path::{Path, PathBuf}, process::Command};

pub const CELL: [f32; 2] = [104., 112.];
const MARGIN: f32 = 16.;
const FONT: &str = r#"font-family="Noto Sans, sans-serif, DejaVu Sans, Liberation Sans" font-size="12.5""#;

pub struct Icon {
    pub path: PathBuf,
    pub image: Asset,
}

pub fn desktop_dir() -> PathBuf {
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let config = env::var_os("XDG_CONFIG_HOME").map_or(home.join(".config"), PathBuf::from);
    let text = fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    let dir = text.lines().find_map(|l| l.strip_prefix("XDG_DESKTOP_DIR=\"")?.strip_suffix('"'));
    dir.map_or(home.join("Desktop"), |d| match d.strip_prefix("$HOME/") {
        Some(rest) => home.join(rest),
        None => d.into(),
    })
}

/// Posición de cada icono: columnas de arriba abajo, dejando libre la barra de tareas.
pub fn place(i: usize, screen_height: f32) -> [f32; 4] {
    let rows = (((screen_height - MARGIN * 2. - 48.) / CELL[1]) as usize).max(1);
    [MARGIN + (i / rows) as f32 * CELL[0], MARGIN + (i % rows) as f32 * CELL[1], CELL[0], CELL[1]]
}

pub fn load() -> Vec<Icon> {
    let mut files: Vec<PathBuf> = fs::read_dir(desktop_dir())
        .into_iter()
        .flatten()
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| !p.file_name().unwrap_or_default().to_string_lossy().starts_with('.'))
        .collect();
    files.sort();
    if files.is_empty() {
        return Vec::new(); // sin iconos no se cargan las fuentes
    }
    let (theme, kinds) = (theme(), kinds(&files));
    let resolvers = usvg::Resolvers { font: &*FONTS, ..Default::default() };
    let icon = |path: PathBuf| {
        let (label, names) = describe(&path, &kinds);
        let file = names.iter().find_map(|n| find(n, &theme));
        let svg = draw(&label, file.as_deref(), &resolvers);
        match render_svg(svg.as_bytes(), &resolvers) {
            Ok(image) => Some(Icon { path, image }),
            Err(e) => {
                eprintln!("vitral: icono {}: {e}", path.display());
                None
            }
        }
    };
    files.into_iter().filter_map(icon).collect()
}

pub fn open(path: &Path) {
    let verb = if path.extension().is_some_and(|e| e == "desktop") { "launch" } else { "open" };
    // En su propio grupo: los límites de memoria y procesador de vitral no deben tocar lo que abras.
    let scope = ["--user", "--scope", "--collect", "--quiet", "gio", verb];
    crate::spawn(Command::new("systemd-run").args(scope).arg(path));
}

fn theme() -> String {
    let out = Command::new("kreadconfig6").args(["--file", "kdeglobals", "--group", "Icons", "--key", "Theme"]).output();
    let name = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if name.is_empty() { "breeze".into() } else { name }
}

fn find(name: &str, theme: &str) -> Option<PathBuf> {
    if name.starts_with('/') {
        return Some(name.into()).filter(|p: &PathBuf| p.exists());
    }
    [theme, "breeze", "hicolor"].iter().find_map(|t| freedesktop_icons::lookup(name).with_size(64).with_theme(t).find())
}

/// Los iconos que `gio` le da a cada archivo. Se preguntan todos juntos: de a uno traba el fondo.
fn kinds(files: &[PathBuf]) -> HashMap<PathBuf, String> {
    let ask = files.iter().filter(|p| p.extension().is_none_or(|e| e != "desktop"));
    // `LANGUAGE`: «local path» se traduce; los nombres de archivo no se tocan.
    let out = Command::new("gio").env("LANGUAGE", "C").args(["info", "-a", "standard::icon"]).args(ask).output();
    read_kinds(&out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default())
}

fn read_kinds(text: &str) -> HashMap<PathBuf, String> {
    let (mut all, mut path) = (HashMap::new(), None);
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("local path: ") {
            path = Some(p);
        }
        if let (Some(p), Some(names)) = (path, line.trim().strip_prefix("standard::icon:")) {
            all.insert(p.into(), names.trim().into());
        }
    }
    all
}

/// Nombre visible y nombres de icono posibles, del más específico al más general.
fn describe(path: &Path, kinds: &HashMap<PathBuf, String>) -> (String, Vec<String>) {
    let fallback = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if path.extension().is_some_and(|e| e == "desktop") {
        let text = fs::read_to_string(path).unwrap_or_default();
        let entry = text.split("\n[").next().unwrap_or_default();
        let get = |k: &str| entry.lines().find_map(|l| Some(l.strip_prefix(k)?.trim_start().strip_prefix('=')?.trim().to_string()));
        let lang = env::var("LANG").unwrap_or_default();
        let local = get(&format!("Name[{}]", lang.get(..2).unwrap_or("en")));
        return (local.or(get("Name")).unwrap_or(fallback), get("Icon").into_iter().chain(["application-x-executable".into()]).collect());
    }
    let names = kinds.get(path).map_or("", String::as_str);
    (fallback, names.split(',').map(|s| s.trim().to_string()).chain(["unknown".into()]).collect())
}

/// Parte el nombre en dos renglones que quepan de verdad; lo que sobra termina en «…».
fn wrap(label: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut rest: Vec<char> = label.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    let text = |c: &[char]| c.iter().collect::<String>();
    let mut lines = Vec::new();
    while !rest.is_empty() && lines.len() < 2 {
        if fits(&text(&rest)) {
            lines.push(text(&rest));
            break;
        }
        let last = lines.len() == 1;
        let shown = |n: usize| text(&rest[..n]).trim_end().to_string() + if last { "…" } else { "" };
        let most = (1..rest.len()).rev().find(|&n| fits(&shown(n))).unwrap_or(1);
        // En el primer renglón, mejor cortar entre palabras.
        let cut = (1..=most).rev().find(|&n| !last && rest[n] == ' ').unwrap_or(most);
        lines.push(shown(cut));
        rest.drain(..cut);
        if rest.first() == Some(&' ') {
            rest.remove(0);
        }
    }
    lines
}

fn text_width(text: &str, resolvers: &usvg::Resolvers) -> f32 {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><text {FONT} y="9">{}</text></svg>"#, escape(text));
    usvg::Tree::from_data(svg.as_bytes(), &Default::default(), resolvers).map_or(0., |t| t.root().abs_bounding_box().map_or(0., |b| b.width()))
}

fn draw(label: &str, icon: Option<&Path>, resolvers: &usvg::Resolvers) -> String {
    let [w, h] = CELL;
    let image = icon.map_or(String::new(), |p| {
        format!(r#"<image x="{}" y="6" width="64" height="64" href="{}"/>"#, w / 2. - 32., escape(&p.to_string_lossy()))
    });
    let text: String = wrap(label, |t| text_width(t, resolvers) <= w - 10.)
        .iter()
        .enumerate()
        .map(|(i, l)| format!(r#"<text x="{}" y="{}">{}</text>"#, w / 2., 86 + i * 15, escape(l)))
        .collect();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">{image}<g {FONT} text-anchor="middle" fill="#fff" stroke="#000" stroke-opacity=".7" stroke-width="3" stroke-linejoin="round" paint-order="stroke">{text}</g></svg>"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_largos_y_caracteres_raros() {
        let short = |t: &str| t.chars().count() <= 14;
        assert_eq!(wrap("Steam", short), ["Steam"]);
        assert_eq!(wrap("un nombre de archivo larguísimo", short), ["un nombre de", "archivo largu…"]);
        assert_eq!(wrap("ñandúñandúñandúñandú", short), ["ñandúñandúñand", "úñandú"]);
        assert!(wrap("  ", short).is_empty());
        let resolvers = usvg::Resolvers { font: &*FONTS, ..Default::default() };
        for name in ["WWWWWWWWWWWWWWWWWWWWWWWWWWWW", "MMMM MMMMMMMMMMMMMMMMMMMMMM", "iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii", "夜の街の写真コレクション二〇二六"] {
            for line in wrap(name, |t| text_width(t, &resolvers) <= CELL[0] - 10.) {
                assert!(text_width(&line, &resolvers) <= CELL[0] - 10., "{line}");
            }
        }
        let svg = draw("<a> & \"b\"", None, &resolvers);
        assert!(render_svg(svg.as_bytes(), &Default::default()).is_ok());
    }

    #[test]
    fn cada_archivo_con_su_icono() {
        let all = read_kinds("uri: x\nlocal path: /e/a b.txt\nattributes:\n  standard::icon: text-plain, text\nuri: y\nlocal path: /e/ñ.png\nattributes:\n  standard::icon: image-png\n");
        assert_eq!((all.len(), all[Path::new("/e/a b.txt")].as_str(), all[Path::new("/e/ñ.png")].as_str()), (2, "text-plain, text", "image-png"));
    }

    #[test]
    fn la_segunda_columna_empieza_arriba() {
        let rows = (0..).take_while(|&i| place(i, 1080.)[0] == place(0, 1080.)[0]).count();
        assert!(place(rows - 1, 1080.)[1] + CELL[1] <= 1080. - 48.);
        assert_eq!(place(rows, 1080.)[1], place(0, 1080.)[1]);
    }
}
