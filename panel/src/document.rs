//! The wallpaper being edited: its layers, undo, pieces and saving. Knows nothing about windows.
use crate::platform::{Os, Service};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use vitral::{
    install::{free_name, slug},
    share::{each_file, stays_inside},
    config::{write_file, wallpapers, pieces},
    bundled, i18n,
    legacy::{MANIFEST, manifest_file, read_manifest},
    tr,
    scene::read,
};
use toml::{Table, Value};

/// Whatever is typed or dragged in one go is undone at once.
const PAUSE: Duration = Duration::from_millis(500);

#[derive(Clone, PartialEq, Default, Debug)]
pub struct State {
    pub table: Table,
    /// Effect code that changed and is not saved.
    pub codes: BTreeMap<String, String>,
}

pub struct Document {
    pub dir: PathBuf,
    /// The installed folder; without it, this is a draft that does not exist for anyone else yet.
    pub id: Option<String>,
    pub current: State,
    saved: State,
    settled: State,
    seen: State,
    change: Instant,
    back: Vec<State>,
    ahead: Vec<State>,
    /// Files brought in during this edit: removed if it is not saved.
    added: Vec<PathBuf>,
}

/// A piece from the catalog.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub dir: PathBuf,
    pub name: String,
    pub group: String,
    pub description: String,
}

pub fn catalog() -> Vec<Piece> {
    let one = |e: fs::DirEntry| {
        let mut table = read_manifest(&e.path()).ok()?;
        if bundled::marked(&e.path()) {
            i18n::localize(&mut table);
        }
        let get = |k: &str| table.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let name = Some(get("name")).filter(|n| !n.is_empty()).unwrap_or(e.file_name().to_string_lossy().into_owned());
        Some(Piece { dir: e.path(), name, group: get("group"), description: get("description") })
    };
    let mut all: Vec<_> = fs::read_dir(pieces()).into_iter().flatten().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).filter_map(one).collect();
    all.sort_by_key(|p| p.name.to_lowercase());
    all
}

pub fn number(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)))
}

/// No extra decimals, so the file stays readable.
pub fn real(v: f64) -> Value {
    Value::Float((v * 1000.).round() / 1000.)
}

fn numbers(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|v| number(Some(v))).collect()).unwrap_or_default()
}

fn set_numbers(layer: &mut Table, key: &str, values: &[f64]) {
    layer.insert(key.into(), Value::Array(values.iter().map(|v| real(*v)).collect()));
}

pub fn kind(layer: &Table) -> &str {
    layer.get("type").and_then(Value::as_str).unwrap_or_default()
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", from.display());
    if from.is_dir() {
        fs::create_dir_all(to).map_err(err)?;
        for e in fs::read_dir(from).map_err(err)?.flatten() {
            copy_dir(&e.path(), &to.join(e.file_name()))?;
        }
        return Ok(());
    }
    fs::create_dir_all(to.parent().unwrap()).and_then(|_| fs::copy(from, to)).map(drop).map_err(err)
}

/// Moves a layer from one canvas to another of a different size.
fn rescale(layer: &mut Table, kx: f64, ky: f64) {
    if (kx - 1.).abs() < 1e-6 && (ky - 1.).abs() < 1e-6 {
        return;
    }
    let scale = |v: &mut Value, k: f64| {
        if let Some(n) = number(Some(v)) {
            *v = real(n * k);
        }
    };
    for (key, value) in layer.iter_mut() {
        match (key.as_str(), value) {
            ("area" | "zone" | "center" | "radius" | "origin" | "board_at", Value::Array(a)) => a.iter_mut().enumerate().for_each(|(i, v)| scale(v, if i % 2 == 0 { kx } else { ky })),
            ("spread", Value::Array(a)) => a.iter_mut().enumerate().for_each(|(i, v)| scale(v, if i == 0 { kx } else { ky })),
            ("size" | "lanes", Value::Array(a)) => a.iter_mut().for_each(|v| scale(v, ky)),
            // The second number is seconds.
            ("sway" | "float", Value::Array(a)) => a.iter_mut().take(1).for_each(|v| scale(v, ky)),
            ("x", v) => scale(v, kx),
            ("y" | "height" | "width" | "spread" | "speed" | "gravity" | "jump" | "scroll" | "sway" | "length" | "scale", v) => scale(v, ky),
            _ => {}
        }
    }
}

/// The same layer moved or resized, from `from` to `to` (x, y, width, height).
pub fn move_to(layer: &Table, describe: [f32; 4], a: [f32; 4]) -> Table {
    let mut c = layer.clone();
    let (describe, a) = (describe.map(f64::from), a.map(f64::from));
    let k = if describe[3] > 0. { a[3] / describe[3] } else { 1. };
    let round = |v: [f64; 4]| v.map(f64::round);
    let get = |key: &str| number(layer.get(key)).unwrap_or_default();
    match kind(layer) {
        "image" | "effect" | "object" => set_numbers(&mut c, "area", &round(a)),
        "button" => set_numbers(&mut c, "zone", &round(a)),
        "light" => {
            set_numbers(&mut c, "center", &[(a[0] + a[2] / 2.).round(), (a[1] + a[3] / 2.).round()]);
            set_numbers(&mut c, "radius", &[(a[2] / 2.).round(), (a[3] / 2.).round()]);
        }
        "text" => {
            c.insert("x".into(), real((a[0] + (get("x") - describe[0]) * k).round()));
            c.insert("y".into(), real(a[1].round()));
            if (k - 1.).abs() > 1e-4 {
                c.insert("height".into(), real((get("height") * k).round().max(6.)));
            }
        }
        "character" => {
            c.insert("x".into(), real(a[0].round()));
            c.insert("y".into(), real(a[1].round()));
            c.insert("width".into(), real(a[2].round()));
            // The clickable part goes with the drawing.
            if let [x, y, w, h] = numbers(layer.get("zone"))[..] {
                set_numbers(&mut c, "zone", &round([a[0] + (x - describe[0]) * k, a[1] + (y - describe[1]) * k, w * k, h * k]));
            }
        }
        "particles" => {
            set_numbers(&mut c, "origin", &[(a[0] + a[2] / 2.).round(), (a[1] + a[3] / 2.).round()]);
            if (a[2] - describe[2]).abs() > 0.5 || (a[3] - describe[3]).abs() > 0.5 {
                set_numbers(&mut c, "spread", &[a[2].round(), a[3].round()]);
            }
        }
        _ => {}
    }
    c
}

/// The ones that get distorted unless resized evenly.
pub fn proportional(kind: &str) -> bool {
    matches!(kind, "image" | "object" | "text" | "character")
}

pub fn movable(kind: &str) -> bool {
    kind != "race"
}

/// Removes what a program that died left unfinished. What belongs to another one still open is not touched.
pub fn clean_drafts() {
    for e in fs::read_dir(wallpapers()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let owner = [".draft-", ".received-", ".borrador-", ".recibido-"].iter().find_map(|p| name.strip_prefix(p)).and_then(|r| r.split('-').next()?.parse::<u32>().ok());
        if owner.is_some_and(|pid| pid != std::process::id() && !Os::alive(pid)) {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

impl Document {
    fn with(dir: PathBuf, id: Option<String>, table: Table) -> Self {
        let e = State { table, codes: BTreeMap::new() };
        Document { dir, id, saved: e.clone(), settled: e.clone(), seen: e.clone(), current: e, change: Instant::now(), back: Vec::new(), ahead: Vec::new(), added: Vec::new() }
    }

    /// A hidden folder nobody else sees until it is saved.
    fn draft() -> Result<PathBuf, String> {
        let dir = wallpapers().join(free_name(&wallpapers(), &format!(".draft-{}", std::process::id()), ""));
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(dir)
    }

    pub fn blank() -> Result<Self, String> {
        let mut table = Table::new();
        table.insert("name".into(), tr!("My wallpaper").into());
        set_numbers(&mut table, "size", &[1920., 1080.]);
        let mut d = Self::with(Self::draft()?, None, table);
        let base = pieces().join("gradient");
        if base.exists() {
            d.piece(&base).inspect_err(|_| drop(fs::remove_dir_all(&d.dir)))?;
        }
        d.added.clear();
        d.settled = d.current.clone();
        Ok(d)
    }

    /// Wallpapers that come with vitral are edited as a copy: on update, the installer puts them back.
    pub fn open(id: &str) -> Result<Self, String> {
        let from = wallpapers().join(id);
        let mut table = read_manifest(&from)?;
        if !bundled::marked(&from) {
            return Ok(Self::with(from, Some(id.into()), table));
        }
        let dir = Self::draft()?;
        copy_dir(&from, &dir).inspect_err(|_| drop(fs::remove_dir_all(&dir)))?;
        bundled::unmark(&dir);
        // From here on it is the person's: its texts stay in their language.
        i18n::localize(&mut table);
        let name = table.get("name").and_then(Value::as_str).unwrap_or(id).to_string();
        table.insert("name".into(), tr!("{0} (my version)", name).into());
        Ok(Self::with(dir, None, table))
    }

    pub fn name(&self) -> &str {
        self.current.table.get("name").and_then(Value::as_str).unwrap_or_default()
    }

    pub fn size(&self) -> [f32; 2] {
        match numbers(self.current.table.get("size"))[..] {
            [w, h] if w > 0. && h > 0. => [w as f32, h as f32],
            _ => [1920., 1080.],
        }
    }

    pub fn layers(&self) -> &[Value] {
        self.current.table.get("layer").and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    pub fn layer(&self, i: usize) -> Option<&Table> {
        self.layers().get(i)?.as_table()
    }

    fn list(&mut self) -> &mut Vec<Value> {
        let v = self.current.table.entry("layer").or_insert(Value::Array(Vec::new()));
        if !v.is_array() {
            *v = Value::Array(Vec::new());
        }
        v.as_array_mut().unwrap()
    }

    pub fn layer_mut(&mut self, i: usize) -> Option<&mut Table> {
        self.list().get_mut(i)?.as_table_mut()
    }

    pub fn add(&mut self, layer: Table) -> usize {
        self.list().push(Value::Table(layer));
        self.layers().len() - 1
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.layers().len() {
            self.list().remove(i);
        }
    }

    pub fn duplicate(&mut self, i: usize) -> Option<usize> {
        let copy = self.layers().get(i)?.clone();
        self.list().insert(i + 1, copy);
        Some(i + 1)
    }

    pub fn swap(&mut self, a: usize, b: usize) -> bool {
        let ok = a.max(b) < self.layers().len();
        if ok {
            self.list().swap(a, b);
        }
        ok
    }

    /// The signals some layer sends or waits for.
    pub fn signals(&self) -> Vec<String> {
        fn look(t: &Table, all: &mut Vec<String>) {
            all.extend(["emits", "event"].iter().filter_map(|k| t.get(*k)?.as_str().map(Into::into)));
            t.get("state").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_table).for_each(|t| look(t, all));
        }
        let mut all = Vec::new();
        self.layers().iter().filter_map(Value::as_table).for_each(|t| look(t, &mut all));
        all.sort();
        all.dedup();
        all
    }

    pub fn code(&self, name: &str) -> Result<String, String> {
        self.current.codes.get(name).map_or_else(|| read(&self.dir.join(name)), |c| Ok(c.clone()))
    }

    pub fn brought(&mut self, name: &str) {
        self.added.push(self.dir.join(name));
    }

    pub fn create_code(&mut self, base: &str, code: &str) -> Result<String, String> {
        let name = free_name(&self.dir, base, ".glsl");
        fs::write(self.dir.join(&name), code).map_err(|e| format!("{name}: {e}"))?;
        self.brought(&name);
        Ok(name)
    }

    /// Adds every layer of a piece, with copies of its files. Returns the first one.
    pub fn piece(&mut self, dir: &Path) -> Result<usize, String> {
        let mut table = read_manifest(dir)?;
        if bundled::marked(dir) {
            i18n::localize(&mut table);
        }
        let [w, h] = self.size().map(f64::from);
        let (kx, ky) = match numbers(table.get("size"))[..] {
            [pw, ph] if pw > 0. && ph > 0. => (w / pw, h / ph),
            _ => (w / 1920., h / 1080.),
        };
        let mut layers = table.get("layer").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        for layer in layers.iter_mut().filter_map(Value::as_table_mut) {
            rescale(layer, kx, ky);
            each_file(layer, &mut |name| {
                if let Some(new) = names.get(name) {
                    *name = new.clone();
                    return Ok(());
                }
                stays_inside(name)?;
                let (from, path) = (dir.join(&*name), Path::new(&*name));
                let (stem, end) = match path.extension() {
                    Some(e) => (path.with_extension("").to_string_lossy().into_owned(), format!(".{}", e.to_string_lossy())),
                    None => (name.clone(), String::new()),
                };
                // If the same file is already there it is shared; if it is another one with the same name, it is renamed.
                let there = self.dir.join(&*name);
                let same = there.is_file() && !self.current.codes.contains_key(name) && fs::read(&there).ok() == fs::read(&from).ok();
                let new = if same { name.clone() } else { free_name(&self.dir, &stem, &end) };
                if !same {
                    copy_dir(&from, &self.dir.join(&new))?;
                    self.added.push(self.dir.join(&new));
                }
                names.insert(name.clone(), new.clone());
                *name = new;
                Ok(())
            })?;
        }
        let first = self.layers().len();
        self.list().extend(layers);
        Ok(first)
    }

    /// Saves these layers as a piece to use in other wallpapers.
    pub fn save_piece(&self, name: &str, which: &[usize]) -> Result<(), String> {
        let dir = pieces().join(free_name(&pieces(), &slug(name), ""));
        let done = (|| {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut layers = Vec::new();
            for mut layer in which.iter().filter_map(|&i| self.layer(i).cloned()) {
                each_file(&mut layer, &mut |name| {
                    stays_inside(name)?;
                    match self.current.codes.get(name) {
                        Some(code) => write_file(&dir.join(&*name), code),
                        None => copy_dir(&self.dir.join(&*name), &dir.join(&*name)),
                    }
                })?;
                layers.push(Value::Table(layer));
            }
            let mut t = Table::new();
            for (k, v) in [("name", name), ("group", "mine")] {
                t.insert(k.into(), v.into());
            }
            for k in ["size", "pixelated"] {
                t.extend(self.current.table.get(k).map(|v| (k.to_string(), v.clone())));
            }
            t.insert("layer".into(), Value::Array(layers));
            write_file(&dir.join(MANIFEST), &text(&t)?)
        })();
        done.inspect_err(|_| drop(fs::remove_dir_all(&dir)))
    }

    pub fn dirty(&self) -> bool {
        self.current != self.saved
    }

    /// Joins consecutive changes into a single undo step. `still`: nothing is being dragged.
    pub fn settle(&mut self, still: bool) {
        if self.current != self.seen {
            (self.seen, self.change) = (self.current.clone(), Instant::now());
        }
        if still && self.current != self.settled && self.change.elapsed() >= PAUSE {
            self.commit();
        }
    }

    pub fn unsettled(&self) -> bool {
        self.current != self.settled
    }

    /// How long since the last change.
    pub fn idle_for(&self) -> Duration {
        self.change.elapsed()
    }

    /// What follows will be another undo step.
    pub fn commit(&mut self) {
        if self.current != self.settled {
            self.back.push(std::mem::replace(&mut self.settled, self.current.clone()));
            self.ahead.clear();
        }
    }

    pub fn can(&self) -> (bool, bool) {
        (!self.back.is_empty() || self.unsettled(), !self.ahead.is_empty() && !self.unsettled())
    }

    pub fn undo(&mut self) {
        self.commit();
        if let Some(e) = self.back.pop() {
            self.ahead.push(std::mem::replace(&mut self.current, e.clone()));
            self.settled = e;
        }
    }

    pub fn redo(&mut self) {
        self.commit();
        if let Some(e) = self.ahead.pop() {
            self.back.push(std::mem::replace(&mut self.current, e.clone()));
            self.settled = e;
        }
    }

    /// Writes everything. Returns the name of the wallpaper's folder.
    pub fn save(&mut self) -> Result<String, String> {
        if self.name().trim().is_empty() {
            return Err(tr!("Give the wallpaper a name before saving it.").into());
        }
        for (name, code) in &self.current.codes {
            write_file(&self.dir.join(name), code)?;
        }
        let (file, old) = (self.dir.join(MANIFEST), manifest_file(&self.dir));
        // The editor does not keep comments: the handwritten version stays next to it.
        let copy = self.dir.join("wallpaper.before.toml");
        if self.id.is_some() && !copy.exists() && read(&old).is_ok_and(|t| t.lines().any(|l| l.trim_start().starts_with('#'))) {
            fs::copy(&old, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
        }
        write_file(&file, &text(&self.current.table)?)?;
        if old != file {
            // It was already read with today's names: leaving it would only confuse.
            fs::remove_file(&old).map_err(|e| format!("{}: {e}", old.display()))?;
        }
        if self.id.is_none() {
            let id = free_name(&wallpapers(), &slug(self.name()), "");
            let to = wallpapers().join(&id);
            fs::rename(&self.dir, &to).map_err(|e| format!("{}: {e}", to.display()))?;
            (self.dir, self.id) = (to, Some(id));
        }
        self.added.clear();
        self.saved = self.current.clone();
        Ok(self.id.clone().unwrap())
    }

    /// Leaves without saving: removes the draft, or what was brought into an existing wallpaper.
    pub fn discard(&mut self) {
        if self.id.is_none() {
            let _ = fs::remove_dir_all(&self.dir);
        }
        for f in self.added.drain(..) {
            let _ = if f.is_dir() { fs::remove_dir_all(&f) } else { fs::remove_file(&f) };
        }
    }
}

fn text(table: &Table) -> Result<String, String> {
    toml::to_string(table).map_err(|e| e.to_string())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// A data folder of its own. Tests that use it go one at a time: the path comes from a process variable.
    pub struct Home(PathBuf, #[allow(dead_code)] MutexGuard<'static, ()>);

    impl Home {
        pub fn fresh() -> Self {
            static ONE: Mutex<()> = Mutex::new(());
            let turn = ONE.lock().unwrap_or_else(PoisonError::into_inner);
            let dir = std::env::temp_dir().join(format!("vitral-home-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("vitral/wallpapers")).unwrap();
            copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../pieces"), &dir.join("vitral/pieces")).unwrap();
            // SAFETY: it only changes while holding the turn.
            unsafe {
                std::env::set_var("XDG_DATA_HOME", &dir);
                std::env::set_var("XDG_CONFIG_HOME", &dir);
            }
            Home(dir, turn)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn load(dir: &Path) -> vitral::scene::Scene {
        vitral::scene::Scene::load(dir).unwrap()
    }

    #[test]
    fn every_piece_can_be_added_and_saved() {
        let _home = Home::fresh();
        let mut d = Document::blank().unwrap();
        let all = catalog();
        assert!(all.len() >= 14 && all.iter().all(|p| !p.description.is_empty() && !p.group.is_empty()));
        all.iter().for_each(|p| assert!(d.piece(&p.dir).is_ok()));
        assert!(vitral::config::list().is_empty(), "a draft does not show in the list");
        d.current.table.insert("name".into(), "My Test!".into());
        let id = d.save().unwrap();
        assert_eq!((id.as_str(), d.dirty()), ("my-test", false));
        load(&wallpapers().join(&id));
        // Editing it again and leaving without saving touches nothing.
        let before = fs::read_dir(wallpapers().join(&id)).unwrap().count();
        let mut again = Document::open(&id).unwrap();
        assert_eq!(again.current, d.current);
        again.create_code("other", "x").unwrap();
        again.discard();
        assert_eq!(fs::read_dir(wallpapers().join(&id)).unwrap().count(), before);
        // A discarded draft disappears completely.
        let mut d = Document::blank().unwrap();
        d.discard();
        assert!(!d.dir.exists());
    }

    #[test]
    fn bundled_wallpapers_are_edited_as_a_copy() {
        let _home = Home::fresh();
        let from = wallpapers().join("brought");
        fs::create_dir_all(from.join("sub")).unwrap();
        fs::write(from.join("wallpaper.toml"), "name = \"Brought\"\n").unwrap();
        fs::write(from.join("sub/a.svg"), "x").unwrap();
        fs::write(from.join(bundled::MARKER), "").unwrap();
        let mut d = Document::open("brought").unwrap();
        assert_eq!((d.name(), &d.id), ("Brought (my version)", &None));
        let id = d.save().unwrap();
        assert!(id == "brought-my-version" && wallpapers().join(&id).join("sub/a.svg").exists() && !wallpapers().join(&id).join(bundled::MARKER).exists());
        assert_eq!(read(&from.join("wallpaper.toml")).unwrap(), "name = \"Brought\"\n");
        // An own one with comments keeps the handwritten version.
        let own = wallpapers().join("own");
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("wallpaper.toml"), "# note\nname = \"Own\"\n").unwrap();
        let mut d = Document::open("own").unwrap();
        d.current.table.insert("pixelated".into(), true.into());
        d.save().unwrap();
        assert!(read(&own.join("wallpaper.before.toml")).unwrap().starts_with("# note") && read(&own.join("wallpaper.toml")).unwrap().contains("pixelated = true"));
    }

    #[test]
    fn own_pieces_carry_their_files_and_keep_existing_ones() {
        let _home = Home::fresh();
        let mut d = Document::blank().unwrap();
        let name = d.create_code("own", "vec4 effect(vec2 uv) { return vec4(uv, 0.0, 1.0); }").unwrap();
        let i = d.add(toml::from_str(&format!("type = \"effect\"\nfile = \"{name}\"")).unwrap());
        d.current.codes.insert(name.clone(), "vec4 effect(vec2 uv) { return vec4(1.0); }".into());
        d.save_piece("My effect", &[i]).unwrap();
        let p = catalog().into_iter().find(|p| p.name == "My effect").unwrap();
        assert!(p.group == "mine" && read(&p.dir.join(&name)).unwrap().contains("vec4(1.0)"), "the code is saved as it is now");
        // When it is brought back the wallpaper's code is different: it is not overwritten.
        let j = d.piece(&p.dir).unwrap();
        assert_eq!(d.layer(j).unwrap()["file"].as_str(), Some("own-2.glsl"));
        // A downloaded piece cannot take files from another folder.
        fs::write(p.dir.join(MANIFEST), "name = \"bad\"\n[[layer]]\ntype = \"image\"\nfile = \"../../secret.png\"").unwrap();
        assert!(d.piece(&p.dir).unwrap_err().contains("outside its folder"));
        d.discard();
    }

    #[test]
    fn effect_in_a_subfolder_is_saved() {
        let _home = Home::fresh();
        let code = |n: u32| format!("vec4 effect(vec2 uv) {{ return vec4({n}.0); }}");
        let dir = wallpapers().join("own");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/x.glsl"), code(1)).unwrap();
        fs::write(dir.join(MANIFEST), "name = \"Own\"\n[[layer]]\ntype = \"effect\"\nfile = \"sub/x.glsl\"").unwrap();
        let mut d = Document::open("own").unwrap();
        d.current.codes.insert("sub/x.glsl".into(), code(2));
        d.save().unwrap();
        assert_eq!(read(&dir.join("sub/x.glsl")).unwrap(), code(2));
        d.save_piece("With folder", &[0]).unwrap();
        assert_eq!(read(&pieces().join("with-folder/sub/x.glsl")).unwrap(), code(2));
    }

    #[test]
    fn cleans_only_what_was_left_unfinished() {
        let _home = Home::fresh();
        let (mine, dead) = (std::process::id(), u32::MAX);
        let names = [format!(".draft-{dead}"), format!(".received-{dead}-2"), format!(".received-{mine}"), "received".into()];
        names.iter().for_each(|n| fs::create_dir_all(wallpapers().join(n)).unwrap());
        clean_drafts();
        assert_eq!(names.map(|n| wallpapers().join(n).exists()), [false, false, true, true]);
    }

    #[test]
    fn undo_and_redo() {
        let mut d = Document::with("/".into(), None, Table::new());
        let set = |d: &mut Document, n: i64| drop(d.current.table.insert("n".into(), n.into()));
        for n in 1..=3 {
            set(&mut d, n);
            d.settle(true);
        }
        assert!(d.can().0 && d.back.is_empty(), "consecutive changes are a single step");
        d.commit();
        set(&mut d, 4);
        d.undo();
        assert_eq!(d.current.table["n"], Value::from(3));
        d.undo();
        assert!(d.current.table.is_empty() && !d.can().0 && !d.dirty());
        d.undo();
        (0..3).for_each(|_| d.redo());
        assert_eq!((&d.current.table["n"], d.can()), (&Value::from(4), (true, false)));
        d.undo();
        set(&mut d, 9);
        assert!(!d.can().1, "a new change clears what could be redone");
    }

    #[test]
    fn move_and_resize_every_kind() {
        let t = |s: &str| toml::from_str::<Table>(s).unwrap();
        let nums = |c: &Table, k: &str| numbers(c.get(k));
        let to = [200., 100., 200., 100.];
        let from = [100., 50., 100., 50.];
        assert_eq!(nums(&move_to(&t("type = \"image\""), from, to), "area"), [200., 100., 200., 100.]);
        assert_eq!(nums(&move_to(&t("type = \"light\""), from, to), "center"), [300., 150.]);
        // Centered at 150: it doubles in size and its center lands on the new center.
        let c = move_to(&t("type = \"text\"\nx = 150\ny = 50\nheight = 30"), from, to);
        assert_eq!((number(c.get("x")), number(c.get("height"))), (Some(300.), Some(60.)));
        let c = move_to(&t("type = \"character\"\nx = 100\ny = 50\nwidth = 100\nzone = [110, 60, 10, 10]"), from, to);
        assert_eq!((nums(&c, "zone"), number(c.get("width"))), (vec![220., 120., 20., 20.], Some(200.)));
        // Just moving them does not change their spread.
        let c = move_to(&t("type = \"particles\"\nspread = 5"), from, [0., 0., 100., 50.]);
        assert_eq!((nums(&c, "origin"), number(c.get("spread"))), (vec![50., 25.], Some(5.)));
    }
}
