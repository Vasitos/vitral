//! The languages of the interface. The text in the code, in English, is the key; `languages/` holds the rest.
use crate::platform::{Locale, Os};
use std::{
    collections::HashMap,
    fmt::{Display, Write},
    sync::{LazyLock, atomic::{AtomicUsize, Ordering::Relaxed}},
};
use toml::{Table, Value};

/// Code, and the name each language gives itself. English goes first: its text is the one in the code.
pub const LANGUAGES: [(&str, &str); 5] = [("en", "English"), ("es", "Español"), ("pt", "Português"), ("fr", "Français"), ("de", "Deutsch")];

const SOURCES: [&str; 4] = [include_str!("../languages/es.toml"), include_str!("../languages/pt.toml"), include_str!("../languages/fr.toml"), include_str!("../languages/de.toml")];

type Catalog = HashMap<String, String>;
static CATALOGS: LazyLock<[Catalog; 4]> = LazyLock::new(|| SOURCES.map(|s| toml::from_str(s).expect("languages/")));
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// `tr!("Close")`, or `tr!("Edit {0}", name)`: the text in the person's language.
#[macro_export]
macro_rules! tr {
    ($text:literal) => { $crate::i18n::tr($text) };
    ($text:literal, $($arg:expr),+ $(,)?) => { $crate::i18n::fill($crate::i18n::tr($text), &[$(&$arg as &dyn std::fmt::Display),+]) };
}

fn index(code: &str) -> Option<usize> {
    let code = code.split(['_', '-', '.']).next()?.to_lowercase();
    LANGUAGES.iter().position(|l| l.0 == code)
}

/// `code` comes from the settings; when empty or unknown, the system's language is used.
pub fn set(code: &str) {
    CURRENT.store(index(code).or_else(|| index(&Os::language(false))).unwrap_or(0), Relaxed);
}

fn find(language: usize, text: &str) -> &str {
    language.checked_sub(1).and_then(|i| CATALOGS[i].get(text)).map_or(text, String::as_str)
}

/// For the tests of tables whose texts are translated when shown.
pub fn missing(text: &str) -> Vec<&'static str> {
    CATALOGS.iter().zip(&LANGUAGES[1..]).filter(|(c, _)| !text.is_empty() && !c.contains_key(text)).map(|(_, l)| l.0).collect()
}

/// Text that is not translated comes out as it is.
pub fn tr(text: &str) -> &str {
    find(CURRENT.load(Relaxed), text)
}

pub fn fill(text: &str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut rest = text;
    // In a single pass, so braces inside an argument stay as they are.
    while let Some((before, after)) = rest.split_once('{') {
        out += before;
        let arg = after.split_once('}').and_then(|(n, tail)| Some((args.get(n.parse::<usize>().ok()?)?, tail)));
        match arg {
            Some((arg, tail)) => (out, rest) = (out + &arg.to_string(), tail),
            None => (out, rest) = (out + "{", after),
        }
    }
    out + rest
}

/// The local time in a `strftime` format, with the days and months in the person's language. A format with a mistake is left
/// as it is: it may be someone else's.
pub fn date(format: &str) -> String {
    static NAMES: LazyLock<chrono::Locale> = LazyLock::new(|| {
        // es_CO.UTF-8 on Linux, es-CO on Windows.
        let full = Os::language(true).split(['.', '@']).next().unwrap_or_default().replace('-', "_");
        let short = full.split('_').next().unwrap_or_default();
        [&full, &format!("{short}_{}", short.to_uppercase())].iter().find_map(|l| l.parse().ok()).unwrap_or(chrono::Locale::en_US)
    });
    date_at(format, chrono::Local::now(), *NAMES)
}

/// The local time, from 0 to 24.
pub fn hour() -> f32 {
    use chrono::Timelike;
    chrono::Local::now().num_seconds_from_midnight() as f32 / 3600.
}

fn date_at(format: &str, at: chrono::DateTime<chrono::Local>, names: chrono::Locale) -> String {
    let mut out = String::new();
    match write!(out, "{}", at.format_localized(format, names)) {
        Ok(()) => out,
        Err(_) => format.into(),
    }
}

/// Translates the texts of a wallpaper or piece that comes with Vitral.
pub fn localize(table: &mut Table) {
    let change = |t: &mut Table, key: &str, to: &dyn Fn(&str) -> String| {
        if let Some(Value::String(s)) = t.get_mut(key) {
            *s = to(s);
        }
    };
    change(table, "name", &|s| tr(s).into());
    change(table, "description", &|s| tr(s).into());
    for layer in table.get_mut("layer").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_table_mut) {
        change(layer, "name", &|s| tr(s).into());
        // The names of days and months come in the system's language: the order of the date goes with them.
        if layer.get("clock").and_then(Value::as_bool) == Some(true) {
            change(layer, "text", &|s| find(index(&Os::language(true)).unwrap_or(0), s).into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs, path::{Path, PathBuf}};

    fn files(dir: &Path, end: &str, all: &mut Vec<PathBuf>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() {
                files(&e.path(), end, all);
            } else if e.path().extension().is_some_and(|x| x == end) {
                all.push(e.path());
            }
        }
    }

    /// The string literals of Rust code. The ones inside `tr!` must be translated.
    fn literals(code: &str) -> Vec<(bool, String)> {
        let mut all = Vec::new();
        let mut from = 0;
        while let Some(start) = code[from..].find('"').map(|i| from + i) {
            let mut end = start + 1;
            while end < code.len() && code.as_bytes()[end] != b'"' {
                end += if code.as_bytes()[end] == b'\\' { 2 } else { 1 };
            }
            let Some(raw) = code.get(start..=end) else { break };
            // TOML writes these strings the same way.
            if let Ok(t) = toml::from_str::<Table>(&format!("a = {raw}")) {
                all.push((code[..start].ends_with("tr!(") && !code[..start].ends_with("include_str!("), t["a"].as_str().unwrap().into()));
            }
            from = end + 1;
        }
        all
    }

    #[test]
    fn dates_in_the_language_of_the_person() {
        use chrono::{Local, Locale, TimeZone};
        let at = Local.with_ymd_and_hms(2026, 12, 5, 9, 7, 3).unwrap();
        assert_eq!(date_at("%H:%M:%S 100%%", at, Locale::en_US), "09:07:03 100%");
        assert_eq!(date_at("%A, %-d de %B", at, Locale::es_CO), "sábado, 5 de diciembre");
        assert_eq!(date_at("%Q %", at, Locale::en_US), "%Q %");
        assert!(date("%A").chars().count() > 3);
    }

    #[test]
    fn every_text_is_in_every_language() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut needed, mut known) = (BTreeSet::new(), BTreeSet::new());
        let mut code = Vec::new();
        files(&root.join("src"), "rs", &mut code);
        files(&root.join("panel/src"), "rs", &mut code);
        for f in code {
            for line in fs::read_to_string(f).unwrap().lines().filter(|l| !l.trim_start().starts_with("//") && !l.contains("($text:literal")) {
                for (used, text) in literals(line) {
                    if used {
                        needed.insert(text.clone());
                    }
                    known.insert(text);
                }
            }
        }
        // What comes with Vitral. What people send to the gallery can stay without translation.
        let (mut manifests, mut effects) = (Vec::new(), Vec::new());
        for dir in ["wallpapers", "pieces", "gallery"] {
            files(&root.join(dir), "toml", &mut manifests);
            files(&root.join(dir), "glsl", &mut effects);
        }
        assert!(manifests.len() > 20 && effects.len() > 10);
        for f in manifests {
            let t: Table = toml::from_str(&fs::read_to_string(&f).unwrap()).unwrap();
            let layers = t.get("layer").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_table);
            let clocks = layers.clone().filter(|l| l.contains_key("clock")).filter_map(|l| l.get("text")).filter(|t| t.as_str().unwrap().contains("%A"));
            let texts = layers.filter_map(|l| l.get("name")).chain(t.get("name")).chain(t.get("description")).chain(clocks);
            let into = if f.starts_with(root.join("gallery")) { &mut known } else { &mut needed };
            into.extend(texts.map(|v| v.as_str().unwrap().to_string()));
        }
        for f in effects {
            let into = if f.starts_with(root.join("gallery")) { &mut known } else { &mut needed };
            into.extend(crate::effect::params(&fs::read_to_string(&f).unwrap()).unwrap().into_iter().map(|p| p.label));
        }
        known.extend(needed.iter().cloned());
        let holes = |s: &str| (0..9).filter(|n| s.contains(&format!("{{{n}}}"))).collect::<Vec<_>>();
        let mut bad = Vec::new();
        for (catalog, (code, _)) in CATALOGS.iter().zip(&LANGUAGES[1..]) {
            bad.extend(needed.iter().filter(|t| !catalog.contains_key(*t)).map(|t| format!("{code}: missing {t:?}")));
            bad.extend(catalog.keys().filter(|t| !known.contains(*t)).map(|t| format!("{code}: unused {t:?}")));
            bad.extend(catalog.iter().filter(|(a, b)| holes(a) != holes(b) || b.trim().is_empty()).map(|(a, _)| format!("{code}: does not match {a:?}")));
        }
        assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn finds_languages_and_fills_texts() {
        assert_eq!(["es_CO.UTF-8", "pt-BR", "FR", "C.UTF-8", ""].map(index), [Some(1), Some(2), Some(3), None, None]);
        assert_eq!(find(1, "Close"), "Cerrar");
        assert_eq!(find(1, "never seen"), "never seen");
        assert_eq!(fill("{1} of {0}, {2} {x}", &[&"{1}", &7]), "7 of {1}, {2} {x}");
    }
}
