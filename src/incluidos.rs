//! Copia los fondos y piezas que trae Vitral a la carpeta de datos de la persona.
use crate::{compartir::usados, config::escribir};
use std::{fs, path::Path};

/// Lo que tiene esta marca lo pone Vitral, y se reemplaza al actualizar.
pub const MARCA: &str = ".incluido";

/// Copia cada carpeta de `from` a `to`. Nunca reemplaza algo de la persona, ni copia un fondo al que le falta su arte.
/// Devuelve lo que no copió y por qué.
pub fn copiar(from: &Path, to: &Path) -> Result<Vec<String>, String> {
    let grupo = |dir: &Path| -> Option<String> {
        let table: toml::Table = toml::from_str(&fs::read_to_string(dir.join("fondo.toml")).ok()?).ok()?;
        Some(table.get("grupo")?.as_str()?.into())
    };
    let mut told = Vec::new();
    for e in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?.flatten() {
        let (dir, id) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if !dir.join("fondo.toml").exists() {
            continue;
        }
        let out = to.join(&id);
        // Antes las piezas no llevaban marca: de esas, son de la persona las que guardó el editor.
        let own = || grupo(&dir).is_none() || grupo(&out).is_none_or(|g| g == "mias");
        if out.exists() && !out.join(MARCA).exists() && own() {
            told.push(format!("«{id}» es tuyo y se queda como está: no copio el que trae Vitral."));
            continue;
        }
        if let Some(name) = usados(&dir)?.into_iter().find(|n| !dir.join(n).exists()) {
            told.push(format!("«{id}» no se copia: le falta su arte ({name})."));
            continue;
        }
        // La marca va primero: si la copia se corta, la próxima vez se completa.
        escribir(&out.join(MARCA), "")?;
        todo(&dir, &out).map_err(|e| format!("{id}: {e}"))?;
    }
    Ok(told)
}

fn todo(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let out = to.join(e.file_name());
        if e.path().is_dir() {
            todo(&e.path(), &out)?;
        } else {
            fs::copy(e.path(), out)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_pisa_lo_tuyo_ni_copia_fondos_sin_su_arte() {
        let base = std::env::temp_dir().join(format!("vitral-copiar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let put = |file: &str, text: &str| escribir(&base.join(file), text).unwrap();
        let new = |name: &str| format!("nombre = \"{name}\"\n");
        put("de/lago/fondo.toml", &new("el de Vitral"));
        put("a/lago/fondo.toml", &new("el mío"));
        put("de/ciudad/fondo.toml", &new("nueva"));
        put("a/ciudad/fondo.toml", &new("vieja"));
        put("a/ciudad/.incluido", "");
        put("de/bar/fondo.toml", "[[capa]]\narchivo = \"hay.svg\"\nestado = [{ archivo = \"falta.tpz\" }]\n");
        put("de/bar/hay.svg", "");
        put("de/pista/fondo.toml", "[[capa]]\ncarpeta = \"corredoras\"\n");
        put("de/completo/fondo.toml", "# \"nada.png\"\n[[capa]]\narchivo = \"sub/hay.svg\"\n");
        put("de/completo/sub/hay.svg", "");
        put("de/lluvia/fondo.toml", "nombre = \"nueva\"\ngrupo = \"clima\"\n");
        put("a/lluvia/fondo.toml", "nombre = \"vieja\"\ngrupo = \"clima\"\n");
        put("de/luces/fondo.toml", "nombre = \"nueva\"\ngrupo = \"clima\"\n");
        put("a/luces/fondo.toml", "nombre = \"mía\"\ngrupo = \"mias\"\n");
        let told = copiar(&base.join("de"), &base.join("a")).unwrap().join("\n");
        let has = |id: &str, text: &str| fs::read_to_string(base.join("a").join(id).join("fondo.toml")).is_ok_and(|t| t.contains(text));
        assert!(has("lago", "el mío") && has("luces", "mía"), "lo tuyo se queda");
        assert!(has("ciudad", "nueva") && has("lluvia", "nueva") && has("completo", "sub"), "lo de Vitral se actualiza");
        assert!(base.join("a/completo/sub/hay.svg").exists());
        assert!(!base.join("a/bar").exists() && !base.join("a/pista").exists(), "sin su arte no se copia");
        assert!(told.contains("falta.tpz") && told.contains("corredoras") && told.contains("«lago» es tuyo"), "{told}");
        fs::remove_dir_all(&base).unwrap();
    }
}
