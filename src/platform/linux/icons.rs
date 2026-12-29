//! Icons from `~/Desktop`, drawn by vitral because its surface covers the desktop's own.
use crate::{asset::{Asset, FONTS, escape, render_svg}, config::{config_file, write_file}};
use resvg::usvg;
use std::{collections::{BTreeMap, HashMap}, env, fs, path::{Path, PathBuf}, process::Command};

pub const CELL: [f32; 2] = [104., 112.];
const MARGIN: f32 = 16.;
/// Where the name starts, from the top of the cell.
pub const NAME: f32 = 72.;
const FONT: &str = r#"font-family="Noto Sans, sans-serif, DejaVu Sans, Liberation Sans" font-size="12.5""#;

pub struct Icon {
    pub path: PathBuf,
    /// What is read under it.
    pub label: String,
    pub image: Asset,
    /// Where it is now, if there is a monitor for it.
    pub spot: Option<Spot>,
}

/// The name of a monitor, and the column and row in it.
pub type Spot = (String, [u32; 2]);
/// Where the person left each file, by its name.
pub type Spots = BTreeMap<String, Spot>;

/// A monitor to put icons on.
pub struct Desk {
    pub name: String,
    pub size: [f32; 2],
    /// The one that takes the icons nobody has moved.
    pub main: bool,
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

/// How many columns and rows fit, leaving the taskbar free.
fn grid([w, h]: [f32; 2]) -> [u32; 2] {
    [(w - MARGIN * 2.) / CELL[0], (h - MARGIN * 2. - 48.) / CELL[1]].map(|n| (n as u32).max(1))
}

pub fn place([column, row]: [u32; 2]) -> [f32; 4] {
    [MARGIN + column as f32 * CELL[0], MARGIN + row as f32 * CELL[1], CELL[0], CELL[1]]
}

/// The cell for an icon dropped with its corner at `p`.
fn nearest(p: [f32; 2], size: [f32; 2]) -> [u32; 2] {
    let most = grid(size);
    [0, 1].map(|i| (((p[i] - MARGIN) / CELL[i]).round().max(0.) as u32).min(most[i] - 1))
}

fn name(icon: &Icon) -> String {
    icon.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Puts each icon where it was left. The rest fill the free cells of the main monitor, in columns from top to bottom.
pub fn arrange(icons: &mut [Icon], left: &Spots, desks: &[Desk]) {
    let mut taken = Vec::new();
    for icon in icons.iter_mut() {
        let fits = |(m, [c, r]): &&Spot| desks.iter().any(|d| d.name == *m && { let [cs, rs] = grid(d.size); *c < cs && *r < rs });
        icon.spot = left.get(&name(icon)).filter(fits).filter(|s| !taken.contains(*s)).cloned();
        taken.extend(icon.spot.clone());
    }
    let Some(main) = desks.iter().find(|d| d.main) else { return };
    let rows = grid(main.size)[1];
    let mut free = (0..).map(|i| (main.name.clone(), [i / rows, i % rows])).filter(|s| !taken.contains(s));
    icons.iter_mut().filter(|i| i.spot.is_none()).for_each(|i| i.spot = free.next());
}

/// Leaves an icon with its corner at `p` of that monitor. If there was another one, they swap places.
pub fn drop_at(icons: &mut [Icon], i: usize, desk: &Desk, p: [f32; 2], left: &mut Spots) {
    // The ones nobody had moved stay where they are seen, instead of filling the gap.
    for icon in icons.iter() {
        if let Some(s) = &icon.spot {
            left.entry(name(icon)).or_insert_with(|| s.clone());
        }
    }
    let to = Some((desk.name.clone(), nearest(p, desk.size)));
    let from = std::mem::replace(&mut icons[i].spot, to.clone());
    if let Some(other) = (0..icons.len()).find(|&n| n != i && icons[n].spot == to) {
        icons[other].spot = from;
        left.extend(icons[other].spot.clone().map(|s| (name(&icons[other]), s)));
    }
    left.extend(to.map(|s| (name(&icons[i]), s)));
    left.retain(|n, _| icons.iter().any(|i| name(i) == *n));
}

/// If the only difference is that a file has another name, it stays where it was. Tells whether that happened.
pub fn follow(old: &[Icon], new: &[Icon], left: &mut Spots) -> bool {
    let missing = |from: &[Icon], other: &[Icon]| from.iter().position(|i| !other.iter().any(|o| o.path == i.path));
    if old.len() != new.len() {
        return false;
    }
    let (Some(before), Some(after)) = (missing(old, new), missing(new, old)) else { return false };
    let same = old.iter().filter(|o| new.iter().any(|n| n.path == o.path)).count() == old.len() - 1;
    let Some(spot) = old[before].spot.clone().filter(|_| same) else { return false };
    left.remove(&name(&old[before]));
    left.insert(name(&new[after]), spot);
    true
}

fn file() -> PathBuf {
    config_file().with_file_name("icons.toml")
}

/// If it cannot be read, the icons go back to their columns.
pub fn read_spots() -> Spots {
    fs::read_to_string(file()).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_spots(left: &Spots) -> Result<(), String> {
    write_file(&file(), &toml::to_string(left).map_err(|e| e.to_string())?)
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
        return Vec::new(); // without icons the fonts are not loaded
    }
    let (theme, kinds) = (theme(), kinds(&files));
    let resolvers = usvg::Resolvers { font: &*FONTS, ..Default::default() };
    let icon = |path: PathBuf| {
        let (label, names) = describe(&path, &kinds);
        let file = names.iter().find_map(|n| find(n, &theme, 64));
        let svg = draw(&label, file.as_deref(), &resolvers);
        match render_svg(svg.as_bytes(), &resolvers) {
            Ok(image) => Some(Icon { path, label, image, spot: None }),
            Err(e) => {
                eprintln!("vitral: icon {}: {e}", path.display());
                None
            }
        }
    };
    files.into_iter().filter_map(icon).collect()
}

pub fn open(path: &Path) {
    let verb = if path.extension().is_some_and(|e| e == "desktop") { "launch" } else { "open" };
    // In its own scope: vitral's memory and processor limits must not affect what you open.
    let scope = ["--user", "--scope", "--collect", "--quiet", "gio", verb];
    crate::spawn(Command::new("systemd-run").args(scope).arg(path));
}

pub fn theme() -> String {
    let out = Command::new("kreadconfig6").args(["--file", "kdeglobals", "--group", "Icons", "--key", "Theme"]).output();
    let name = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if name.is_empty() { "breeze".into() } else { name }
}

pub fn find(name: &str, theme: &str, size: u16) -> Option<PathBuf> {
    if name.starts_with('/') {
        return Some(name.into()).filter(|p: &PathBuf| p.exists());
    }
    [theme, "breeze", "hicolor"].iter().find_map(|t| freedesktop_icons::lookup(name).with_size(size).with_theme(t).find())
}

/// The icons `gio` gives each file. Asked all at once: one at a time freezes the wallpaper.
fn kinds(files: &[PathBuf]) -> HashMap<PathBuf, String> {
    let ask = files.iter().filter(|p| p.extension().is_none_or(|e| e != "desktop"));
    // `LANGUAGE`: "local path" gets translated; file names are left alone.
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

/// Visible name and possible icon names, from most specific to most general.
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

/// Splits the name into two lines that really fit; what is left over ends in "…".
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
        // On the first line, better to break between words.
        let cut = (1..=most).rev().find(|&n| !last && rest[n] == ' ').unwrap_or(most);
        lines.push(shown(cut));
        rest.drain(..cut);
        if rest.first() == Some(&' ') {
            rest.remove(0);
        }
    }
    lines
}

pub fn text_width(text: &str, font: &str, resolvers: &usvg::Resolvers) -> f32 {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><text {font} y="9">{}</text></svg>"#, escape(text));
    usvg::Tree::from_data(svg.as_bytes(), &Default::default(), resolvers).map_or(0., |t| t.root().abs_bounding_box().map_or(0., |b| b.width()))
}

fn draw(label: &str, icon: Option<&Path>, resolvers: &usvg::Resolvers) -> String {
    let [w, h] = CELL;
    let image = icon.map_or(String::new(), |p| {
        format!(r#"<image x="{}" y="6" width="64" height="64" href="{}"/>"#, w / 2. - 32., escape(&p.to_string_lossy()))
    });
    let text: String = wrap(label, |t| text_width(t, FONT, resolvers) <= w - 10.)
        .iter()
        .enumerate()
        .map(|(i, l)| format!(r#"<text x="{}" y="{}">{}</text>"#, w / 2., NAME + 14. + i as f32 * 15., escape(l)))
        .collect();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">{image}<g {FONT} text-anchor="middle" fill="#fff" stroke="#000" stroke-opacity=".7" stroke-width="3" stroke-linejoin="round" paint-order="stroke">{text}</g></svg>"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_and_odd_characters() {
        let short = |t: &str| t.chars().count() <= 14;
        assert_eq!(wrap("Steam", short), ["Steam"]);
        assert_eq!(wrap("an extremely long file name", short), ["an extremely", "long file name"]);
        assert_eq!(wrap("ñandúñandúñandúñandú", short), ["ñandúñandúñand", "úñandú"]);
        assert!(wrap("  ", short).is_empty());
        let resolvers = usvg::Resolvers { font: &*FONTS, ..Default::default() };
        for name in ["WWWWWWWWWWWWWWWWWWWWWWWWWWWW", "MMMM MMMMMMMMMMMMMMMMMMMMMM", "iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii", "夜の街の写真コレクション二〇二六"] {
            for line in wrap(name, |t| text_width(t, FONT, &resolvers) <= CELL[0] - 10.) {
                assert!(text_width(&line, FONT, &resolvers) <= CELL[0] - 10., "{line}");
            }
        }
        let svg = draw("<a> & \"b\"", None, &resolvers);
        assert!(render_svg(svg.as_bytes(), &Default::default()).is_ok());
    }

    #[test]
    fn every_file_gets_its_icon() {
        let all = read_kinds("uri: x\nlocal path: /e/a b.txt\nattributes:\n  standard::icon: text-plain, text\nuri: y\nlocal path: /e/ñ.png\nattributes:\n  standard::icon: image-png\n");
        assert_eq!((all.len(), all[Path::new("/e/a b.txt")].as_str(), all[Path::new("/e/ñ.png")].as_str()), (2, "text-plain, text", "image-png"));
    }

    #[test]
    fn icons_stay_where_they_are_left() {
        let desk = |name: &str, main| Desk { name: name.into(), size: [1920., 1080.], main };
        let both = [desk("A", true), desk("B", false)];
        let mut icons: Vec<Icon> = (0..10).map(|n| Icon { path: format!("/d/{n}.txt").into(), label: String::new(), image: Asset::rgba(1, 1, vec![0; 4]), spot: None }).collect();
        let spots = |icons: &[Icon]| icons.iter().map(|i| i.spot.clone().unwrap()).collect::<Vec<_>>();
        let at = |m: &str, c, r| (m.to_string(), [c, r]);
        let mut left = Spots::new();
        arrange(&mut icons, &left, &both);
        let rows = grid(both[0].size)[1];
        assert!(place([0, rows - 1])[1] + CELL[1] <= 1080. - 48.);
        assert_eq!((&spots(&icons)[0], &spots(&icons)[rows as usize]), (&at("A", 0, 0), &at("A", 1, 0)), "in columns");

        let before = spots(&icons);
        let [x, y, ..] = place([5, 3]);
        drop_at(&mut icons, 0, &both[1], [x + 30., y - 30.], &mut left);
        assert_eq!(spots(&icons)[0], at("B", 5, 3), "to the closest cell, also of another monitor");
        assert_eq!(spots(&icons)[1..], before[1..], "the others do not move");
        let [x, y, ..] = place([0, 2]);
        drop_at(&mut icons, 1, &both[0], [x, y], &mut left);
        assert_eq!((&spots(&icons)[1], &spots(&icons)[2]), (&at("A", 0, 2), &at("A", 0, 1)), "they swap");
        drop_at(&mut icons, 3, &both[0], [-500., 9000.], &mut left);
        assert_eq!(spots(&icons)[3], at("A", 0, rows - 1), "never off the screen");

        let after = spots(&icons);
        let read: Spots = toml::from_str(&toml::to_string(&left).unwrap()).unwrap();
        icons.iter_mut().for_each(|i| i.spot = None);
        arrange(&mut icons, &read, &both);
        assert_eq!(spots(&icons), after, "and they are still there next time");
        arrange(&mut icons, &read, &both[..1]);
        assert_eq!(spots(&icons)[0], at("A", 0, 0), "without its monitor it comes to the main one");
        arrange(&mut icons, &read, &both);
        assert_eq!(spots(&icons), after, "and it goes back");

        let mut renamed: Vec<Icon> = icons.iter().map(|i| Icon { path: i.path.clone(), label: String::new(), image: Asset::rgba(1, 1, vec![0; 4]), spot: None }).collect();
        let mut left = Spots::new();
        assert!(!follow(&icons, &renamed, &mut left) && !follow(&icons, &renamed[1..], &mut left));
        renamed[4].path = "/d/zz.txt".into();
        assert!(follow(&icons, &renamed, &mut left));
        arrange(&mut renamed, &left, &both);
        assert_eq!(spots(&renamed)[4], after[4], "with another name it stays there");

        arrange(&mut icons, &Spots::new(), &both[1..]);
        assert!(icons.iter().all(|i| i.spot.is_none()));
    }
}
