//! Un fondo en un solo archivo `.vitral`: un tar comprimido con `fondo.toml` y lo que usa.
//! Puede venir de cualquiera, así que al abrirlo no se confía en nada de lo que trae.
use crate::{
    agregar::{libre, slug},
    config::fondos,
    scene::{Scene, read},
};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};
use toml::{Table, Value};

pub const EXTENSION: &str = "vitral";
/// Lo más que puede ocupar un fondo ya descomprimido.
const TOPE: u64 = 1 << 30;
const ARCHIVOS: usize = 5000;

/// Recorre todos los archivos que nombra una capa.
pub fn archivos(capa: &mut Table, f: &mut dyn FnMut(&mut String) -> Result<(), String>) -> Result<(), String> {
    for key in ["archivo", "archivos", "carpeta", "salida", "meta", "sombra", "polvo", "animo", "tablero"] {
        match capa.get_mut(key) {
            Some(Value::String(s)) => f(s)?,
            Some(Value::Array(a)) => {
                for v in a {
                    if let Value::String(s) = v {
                        f(s)?;
                    }
                }
            }
            _ => {}
        }
    }
    for state in capa.get_mut("estado").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(t) = state.as_table_mut() {
            archivos(t, f)?;
        }
    }
    Ok(())
}

/// Un archivo de un fondo ajeno nunca puede apuntar afuera de su carpeta.
pub fn adentro(name: &str) -> Result<(), String> {
    let ok = !name.is_empty() && Path::new(name).components().all(|c| matches!(c, Component::Normal(_)));
    if ok { Ok(()) } else { Err(format!("«{name}» apunta fuera de su carpeta")) }
}

fn sirve(path: &Path) -> bool {
    path == Path::new("fondo.toml") || path.extension().and_then(|e| e.to_str()).is_some_and(|e| ["glsl", "png", "svg", "tpz", "tira"].contains(&e))
}

/// Lo que nombra el `fondo.toml` de `dir`, con su ruta dentro de la carpeta.
pub(crate) fn usados(dir: &Path) -> Result<Vec<String>, String> {
    let mut table: Table = toml::from_str(&read(&dir.join("fondo.toml"))?).map_err(|e| format!("fondo.toml:\n{e}"))?;
    let mut all = Vec::new();
    for capa in table.get_mut("capa").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_table_mut) {
        archivos(capa, &mut |name| {
            adentro(name)?;
            all.push(name.clone());
            Ok(())
        })?;
    }
    Ok(all)
}

fn juntar(dir: &Path, name: PathBuf, all: &mut BTreeMap<PathBuf, PathBuf>) -> Result<(), String> {
    let path = dir.join(&name);
    if path.is_dir() {
        for e in fs::read_dir(&path).map_err(|e| format!("{}: {e}", path.display()))?.flatten() {
            juntar(dir, name.join(e.file_name()), all)?;
        }
    } else if sirve(&name) {
        all.insert(name, path);
    }
    Ok(())
}

/// Guarda en `out` el fondo de `dir`: solo lo que usa, no lo demás que haya en su carpeta.
pub fn guardar(dir: &Path, out: &Path) -> Result<(), String> {
    let mut all = BTreeMap::new();
    for name in usados(dir)?.into_iter().chain(["fondo.toml".into()]) {
        juntar(dir, name.into(), &mut all)?;
    }
    let temp = out.with_extension("vitral.parte");
    let write = || -> io::Result<()> {
        let mut tar = tar::Builder::new(GzEncoder::new(File::create(&temp)?, Compression::default()));
        for (name, path) in &all {
            let file = File::open(path)?;
            // Sin dueño ni fechas: el archivo no dice nada de quien lo comparte.
            let mut head = tar::Header::new_gnu();
            head.set_size(file.metadata()?.len());
            head.set_mode(0o644);
            tar.append_data(&mut head, name, file)?;
        }
        tar.into_inner()?.finish()?.sync_all()?;
        fs::rename(&temp, out)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("{}: {e}", out.display())
    })
}

/// Instala el fondo que trae `file`. Devuelve el nombre de su carpeta.
pub fn abrir(file: &Path) -> Result<String, String> {
    let temp = fondos().join(libre(&fondos(), &format!(".recibido-{}", std::process::id()), ""));
    fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let done = sacar(file, &temp).and_then(|name| {
        let id = libre(&fondos(), &slug(&name), "");
        fs::rename(&temp, fondos().join(&id)).map_err(|e| e.to_string())?;
        Ok(id)
    });
    done.inspect_err(|_| drop(fs::remove_dir_all(&temp)))
}

fn sacar(file: &Path, dir: &Path) -> Result<String, String> {
    let broken = |_: io::Error| "ese archivo está dañado o no es un fondo de Vitral".to_string();
    // El límite va sobre lo descomprimido: un archivo chico puede traer una cantidad enorme de datos.
    let raw = GzDecoder::new(File::open(file).map_err(|e| format!("{}: {e}", file.display()))?).take(TOPE);
    let mut tar = tar::Archive::new(raw);
    for (n, entry) in tar.entries().map_err(broken)?.enumerate() {
        let mut entry = entry.map_err(broken)?;
        let name = entry.path().map_err(broken)?.into_owned();
        if n >= ARCHIVOS {
            return Err("ese fondo trae demasiados archivos".into());
        }
        adentro(&name.to_string_lossy())?;
        if !entry.header().entry_type().is_file() || !sirve(&name) {
            return Err(format!("ese fondo trae algo que no debería: «{}»", name.display()));
        }
        let to = dir.join(&name);
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut out = File::create_new(&to).map_err(|e| format!("{}: {e}", name.display()))?;
        let size = io::copy(&mut entry, &mut out).map_err(broken)?;
        if size != entry.size() {
            return Err("ese archivo está incompleto o es demasiado grande".into());
        }
    }
    usados(dir)?;
    Ok(Scene::load(dir)?.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tar(files: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
        let mut b = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (name, kind, data) in files {
            let mut h = tar::Header::new_gnu();
            // A mano, porque `tar` no deja escribir rutas malas.
            h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            h.set_entry_type(*kind);
            h.set_size(data.len() as u64);
            h.set_cksum();
            b.append(&h, *data).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn va_y_vuelve_solo_con_lo_que_usa() {
        let base = std::env::temp_dir().join(format!("vitral-compartir-{}", std::process::id()));
        let (from, to) = (base.join("a"), base.join("b"));
        fs::create_dir_all(from.join("sub")).unwrap();
        fs::create_dir_all(&to).unwrap();
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>";
        for f in ["sub/a.svg", "privada.svg", ".incluido"] {
            fs::write(from.join(f), svg).unwrap();
        }
        fs::write(from.join("fondo.toml"), "nombre = 'Mío'\n[[capa]]\ntipo = 'imagen'\narchivo = 'sub/a.svg'").unwrap();
        let file = base.join("x.vitral");
        guardar(&from, &file).unwrap();
        assert_eq!(sacar(&file, &to).unwrap(), "Mío");
        assert!(to.join("sub/a.svg").exists() && !to.join("privada.svg").exists() && !to.join(".incluido").exists());
        // Cortado a la mitad se rechaza.
        let bytes = fs::read(&file).unwrap();
        fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
        let _ = fs::remove_dir_all(&to);
        fs::create_dir_all(&to).unwrap();
        assert!(sacar(&file, &to).is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn no_acepta_archivos_tramposos() {
        use tar::EntryType as E;
        let base = std::env::temp_dir().join(format!("vitral-trampas-{}", std::process::id()));
        let good: (&str, E, &[u8]) = ("fondo.toml", E::Regular, b"nombre = 'x'");
        for (i, (files, want)) in [
            (vec![good, ("../fuera.png", E::Regular, b"x" as &[u8])], "fuera de su carpeta"),
            (vec![good, ("/tmp/fuera.png", E::Regular, b"x")], "fuera de su carpeta"),
            (vec![good, ("a.png", E::Symlink, b"")], "no debería"),
            (vec![good, ("a.sh", E::Regular, b"x")], "no debería"),
            (vec![good, ("sub/fondo.toml", E::Regular, b"x")], "no debería"),
            (vec![good, good], "fondo.toml"),
            (vec![("fondo.toml", E::Regular, b"nombre = 'x'\n[[capa]]\ntipo = 'imagen'\narchivo = '/etc/x.png'")], "fuera de su carpeta"),
            (vec![], "fondo.toml"),
        ]
        .into_iter()
        .enumerate()
        {
            let dir = base.join(format!("{i}/dentro"));
            fs::create_dir_all(&dir).unwrap();
            let file = base.join("x.vitral");
            fs::write(&file, tar(&files)).unwrap();
            let e = sacar(&file, &dir).unwrap_err();
            assert!(e.contains(want), "{i}: {e}");
            assert!(!base.join(format!("{i}/fuera.png")).exists());
        }
        fs::write(base.join("x.vitral"), "esto no es un fondo").unwrap();
        assert!(sacar(&base.join("x.vitral"), &base).unwrap_err().contains("dañado"));
        let _ = fs::remove_dir_all(&base);
    }
}
