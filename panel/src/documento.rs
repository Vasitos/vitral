//! El fondo que se está editando: sus capas, deshacer, piezas y guardado. No sabe de ventanas.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use vitral::{
    agregar::{libre, slug},
    compartir::{adentro, archivos},
    config::{escribir, fondos, piezas},
    incluidos::MARCA,
    scene::read,
};
use toml::{Table, Value};

/// Lo que se teclea o arrastra seguido se deshace de una vez.
const PAUSA: Duration = Duration::from_millis(500);

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Estado {
    pub tabla: Table,
    /// Código de efectos cambiado y sin guardar.
    pub codigos: BTreeMap<String, String>,
}

pub struct Documento {
    pub dir: PathBuf,
    /// La carpeta instalada; sin ella es un borrador que todavía no existe para nadie más.
    pub id: Option<String>,
    pub ahora: Estado,
    guardado: Estado,
    asentado: Estado,
    visto: Estado,
    cambio: Instant,
    atras: Vec<Estado>,
    adelante: Vec<Estado>,
    /// Archivos traídos en esta edición: si no se guarda, se quitan.
    nuevos: Vec<PathBuf>,
}

/// Una pieza del catálogo.
#[derive(Clone, Debug, PartialEq)]
pub struct Pieza {
    pub dir: PathBuf,
    pub nombre: String,
    pub grupo: String,
    pub descripcion: String,
}

pub fn catalogo() -> Vec<Pieza> {
    let one = |e: fs::DirEntry| {
        let table: Table = toml::from_str(&fs::read_to_string(e.path().join("fondo.toml")).ok()?).ok()?;
        let get = |k: &str| table.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let nombre = Some(get("nombre")).filter(|n| !n.is_empty()).unwrap_or(e.file_name().to_string_lossy().into_owned());
        Some(Pieza { dir: e.path(), nombre, grupo: get("grupo"), descripcion: get("descripcion") })
    };
    let mut all: Vec<_> = fs::read_dir(piezas()).into_iter().flatten().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).filter_map(one).collect();
    all.sort_by_key(|p| p.nombre.to_lowercase());
    all
}

pub fn numero(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)))
}

/// Sin decimales de más, para que el archivo se pueda leer.
pub fn real(v: f64) -> Value {
    Value::Float((v * 1000.).round() / 1000.)
}

fn numeros(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|v| numero(Some(v))).collect()).unwrap_or_default()
}

fn poner(capa: &mut Table, key: &str, values: &[f64]) {
    capa.insert(key.into(), Value::Array(values.iter().map(|v| real(*v)).collect()));
}

pub fn tipo(capa: &Table) -> &str {
    capa.get("tipo").and_then(Value::as_str).unwrap_or_default()
}

fn copiar(from: &Path, to: &Path) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", from.display());
    if from.is_dir() {
        fs::create_dir_all(to).map_err(err)?;
        for e in fs::read_dir(from).map_err(err)?.flatten() {
            copiar(&e.path(), &to.join(e.file_name()))?;
        }
        return Ok(());
    }
    fs::create_dir_all(to.parent().unwrap()).and_then(|_| fs::copy(from, to)).map(drop).map_err(err)
}

/// Pasa una capa de un lienzo a otro de distinto tamaño.
fn escalar(capa: &mut Table, kx: f64, ky: f64) {
    if (kx - 1.).abs() < 1e-6 && (ky - 1.).abs() < 1e-6 {
        return;
    }
    let scale = |v: &mut Value, k: f64| {
        if let Some(n) = numero(Some(v)) {
            *v = real(n * k);
        }
    };
    for (key, value) in capa.iter_mut() {
        match (key.as_str(), value) {
            ("area" | "zona" | "centro" | "radio" | "origen" | "tablero_en", Value::Array(a)) => a.iter_mut().enumerate().for_each(|(i, v)| scale(v, if i % 2 == 0 { kx } else { ky })),
            ("dispersion", Value::Array(a)) => a.iter_mut().enumerate().for_each(|(i, v)| scale(v, if i == 0 { kx } else { ky })),
            ("tamano" | "carriles", Value::Array(a)) => a.iter_mut().for_each(|v| scale(v, ky)),
            // El segundo número son los segundos.
            ("vaiven" | "flotar", Value::Array(a)) => a.iter_mut().take(1).for_each(|v| scale(v, ky)),
            ("x", v) => scale(v, kx),
            ("y" | "alto" | "ancho" | "dispersion" | "velocidad" | "gravedad" | "salto" | "correr" | "vaiven" | "largo" | "escala", v) => scale(v, ky),
            _ => {}
        }
    }
}

/// La misma capa movida o agrandada, de `de` a `a` (x, y, ancho, alto).
pub fn llevar(capa: &Table, de: [f32; 4], a: [f32; 4]) -> Table {
    let mut c = capa.clone();
    let (de, a) = (de.map(f64::from), a.map(f64::from));
    let k = if de[3] > 0. { a[3] / de[3] } else { 1. };
    let round = |v: [f64; 4]| v.map(f64::round);
    let get = |key: &str| numero(capa.get(key)).unwrap_or_default();
    match tipo(capa) {
        "imagen" | "efecto" | "objeto" => poner(&mut c, "area", &round(a)),
        "boton" => poner(&mut c, "zona", &round(a)),
        "luz" => {
            poner(&mut c, "centro", &[(a[0] + a[2] / 2.).round(), (a[1] + a[3] / 2.).round()]);
            poner(&mut c, "radio", &[(a[2] / 2.).round(), (a[3] / 2.).round()]);
        }
        "texto" => {
            c.insert("x".into(), real((a[0] + (get("x") - de[0]) * k).round()));
            c.insert("y".into(), real(a[1].round()));
            if (k - 1.).abs() > 1e-4 {
                c.insert("alto".into(), real((get("alto") * k).round().max(6.)));
            }
        }
        "personaje" => {
            c.insert("x".into(), real(a[0].round()));
            c.insert("y".into(), real(a[1].round()));
            c.insert("ancho".into(), real(a[2].round()));
            // La parte que responde al clic va con el dibujo.
            if let [x, y, w, h] = numeros(capa.get("zona"))[..] {
                poner(&mut c, "zona", &round([a[0] + (x - de[0]) * k, a[1] + (y - de[1]) * k, w * k, h * k]));
            }
        }
        "particulas" => {
            poner(&mut c, "origen", &[(a[0] + a[2] / 2.).round(), (a[1] + a[3] / 2.).round()]);
            if (a[2] - de[2]).abs() > 0.5 || (a[3] - de[3]).abs() > 0.5 {
                poner(&mut c, "dispersion", &[a[2].round(), a[3].round()]);
            }
        }
        _ => {}
    }
    c
}

/// Los que se deforman si no se agrandan parejo.
pub fn proporcional(tipo: &str) -> bool {
    matches!(tipo, "imagen" | "objeto" | "texto" | "personaje")
}

pub fn se_mueve(tipo: &str) -> bool {
    tipo != "carrera"
}

/// Quita lo que dejó a medias un programa que se cerró de golpe. Lo de otro que siga abierto no se tocan.
pub fn limpiar_borradores() {
    for e in fs::read_dir(fondos()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let owner = name.strip_prefix(".borrador-").or(name.strip_prefix(".recibido-")).and_then(|r| r.split('-').next()?.parse::<u32>().ok());
        if owner.is_some_and(|pid| pid != std::process::id() && !crate::sistema::vivo(pid)) {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

impl Documento {
    fn con(dir: PathBuf, id: Option<String>, tabla: Table) -> Self {
        let e = Estado { tabla, codigos: BTreeMap::new() };
        Documento { dir, id, guardado: e.clone(), asentado: e.clone(), visto: e.clone(), ahora: e, cambio: Instant::now(), atras: Vec::new(), adelante: Vec::new(), nuevos: Vec::new() }
    }

    /// Una carpeta oculta, que nadie más ve hasta guardar.
    fn borrador() -> Result<PathBuf, String> {
        let dir = fondos().join(libre(&fondos(), &format!(".borrador-{}", std::process::id()), ""));
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(dir)
    }

    pub fn nuevo() -> Result<Self, String> {
        let mut tabla = Table::new();
        tabla.insert("nombre".into(), "Mi fondo".into());
        poner(&mut tabla, "tamano", &[1920., 1080.]);
        let mut d = Self::con(Self::borrador()?, None, tabla);
        let base = piezas().join("degradado");
        if base.exists() {
            d.pieza(&base).inspect_err(|_| drop(fs::remove_dir_all(&d.dir)))?;
        }
        d.nuevos.clear();
        d.asentado = d.ahora.clone();
        Ok(d)
    }

    /// Los fondos que trae vitral se editan en una copia: al actualizar, el instalador los vuelve a poner.
    pub fn abrir(id: &str) -> Result<Self, String> {
        let from = fondos().join(id);
        let file = from.join("fondo.toml");
        let mut tabla: Table = toml::from_str(&read(&file)?).map_err(|e| format!("{}:\n{e}", file.display()))?;
        if !from.join(MARCA).exists() {
            return Ok(Self::con(from, Some(id.into()), tabla));
        }
        let dir = Self::borrador()?;
        copiar(&from, &dir).and_then(|_| fs::remove_file(dir.join(MARCA)).map_err(|e| e.to_string())).inspect_err(|_| drop(fs::remove_dir_all(&dir)))?;
        let nombre = tabla.get("nombre").and_then(Value::as_str).unwrap_or(id).to_string();
        tabla.insert("nombre".into(), format!("{nombre} (mi versión)").into());
        Ok(Self::con(dir, None, tabla))
    }

    pub fn nombre(&self) -> &str {
        self.ahora.tabla.get("nombre").and_then(Value::as_str).unwrap_or_default()
    }

    pub fn tamano(&self) -> [f32; 2] {
        match numeros(self.ahora.tabla.get("tamano"))[..] {
            [w, h] if w > 0. && h > 0. => [w as f32, h as f32],
            _ => [1920., 1080.],
        }
    }

    pub fn capas(&self) -> &[Value] {
        self.ahora.tabla.get("capa").and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    pub fn capa(&self, i: usize) -> Option<&Table> {
        self.capas().get(i)?.as_table()
    }

    fn lista(&mut self) -> &mut Vec<Value> {
        let v = self.ahora.tabla.entry("capa").or_insert(Value::Array(Vec::new()));
        if !v.is_array() {
            *v = Value::Array(Vec::new());
        }
        v.as_array_mut().unwrap()
    }

    pub fn capa_mut(&mut self, i: usize) -> Option<&mut Table> {
        self.lista().get_mut(i)?.as_table_mut()
    }

    pub fn agregar(&mut self, capa: Table) -> usize {
        self.lista().push(Value::Table(capa));
        self.capas().len() - 1
    }

    pub fn quitar(&mut self, i: usize) {
        if i < self.capas().len() {
            self.lista().remove(i);
        }
    }

    pub fn duplicar(&mut self, i: usize) -> Option<usize> {
        let copy = self.capas().get(i)?.clone();
        self.lista().insert(i + 1, copy);
        Some(i + 1)
    }

    pub fn intercambiar(&mut self, a: usize, b: usize) -> bool {
        let ok = a.max(b) < self.capas().len();
        if ok {
            self.lista().swap(a, b);
        }
        ok
    }

    /// Las señales que alguna capa manda o espera.
    pub fn senales(&self) -> Vec<String> {
        fn mira(t: &Table, all: &mut Vec<String>) {
            all.extend(["emite", "evento"].iter().filter_map(|k| t.get(*k)?.as_str().map(Into::into)));
            t.get("estado").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_table).for_each(|t| mira(t, all));
        }
        let mut all = Vec::new();
        self.capas().iter().filter_map(Value::as_table).for_each(|t| mira(t, &mut all));
        all.sort();
        all.dedup();
        all
    }

    pub fn codigo(&self, name: &str) -> Result<String, String> {
        self.ahora.codigos.get(name).map_or_else(|| read(&self.dir.join(name)), |c| Ok(c.clone()))
    }

    pub fn trajo(&mut self, name: &str) {
        self.nuevos.push(self.dir.join(name));
    }

    pub fn crear_codigo(&mut self, base: &str, code: &str) -> Result<String, String> {
        let name = libre(&self.dir, base, ".glsl");
        fs::write(self.dir.join(&name), code).map_err(|e| format!("{name}: {e}"))?;
        self.trajo(&name);
        Ok(name)
    }

    /// Agrega todas las capas de una pieza, con copias de sus archivos. Devuelve la primera.
    pub fn pieza(&mut self, dir: &Path) -> Result<usize, String> {
        let file = dir.join("fondo.toml");
        let table: Table = toml::from_str(&read(&file)?).map_err(|e| format!("{}:\n{e}", file.display()))?;
        let [w, h] = self.tamano().map(f64::from);
        let (kx, ky) = match numeros(table.get("tamano"))[..] {
            [pw, ph] if pw > 0. && ph > 0. => (w / pw, h / ph),
            _ => (w / 1920., h / 1080.),
        };
        let mut layers = table.get("capa").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        for capa in layers.iter_mut().filter_map(Value::as_table_mut) {
            escalar(capa, kx, ky);
            archivos(capa, &mut |name| {
                if let Some(new) = names.get(name) {
                    *name = new.clone();
                    return Ok(());
                }
                adentro(name)?;
                let (from, path) = (dir.join(&*name), Path::new(&*name));
                let (stem, end) = match path.extension() {
                    Some(e) => (path.with_extension("").to_string_lossy().into_owned(), format!(".{}", e.to_string_lossy())),
                    None => (name.clone(), String::new()),
                };
                // Si ya está el mismo archivo se comparte; si es otro con el mismo nombre, se renombra.
                let there = self.dir.join(&*name);
                let same = there.is_file() && !self.ahora.codigos.contains_key(name) && fs::read(&there).ok() == fs::read(&from).ok();
                let new = if same { name.clone() } else { libre(&self.dir, &stem, &end) };
                if !same {
                    copiar(&from, &self.dir.join(&new))?;
                    self.nuevos.push(self.dir.join(&new));
                }
                names.insert(name.clone(), new.clone());
                *name = new;
                Ok(())
            })?;
        }
        let first = self.capas().len();
        self.lista().extend(layers);
        Ok(first)
    }

    /// Guarda estas capas como pieza para usarlas en otros fondos.
    pub fn guardar_pieza(&self, nombre: &str, cuales: &[usize]) -> Result<(), String> {
        let dir = piezas().join(libre(&piezas(), &slug(nombre), ""));
        let done = (|| {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut layers = Vec::new();
            for mut capa in cuales.iter().filter_map(|&i| self.capa(i).cloned()) {
                archivos(&mut capa, &mut |name| {
                    adentro(name)?;
                    match self.ahora.codigos.get(name) {
                        Some(code) => escribir(&dir.join(&*name), code),
                        None => copiar(&self.dir.join(&*name), &dir.join(&*name)),
                    }
                })?;
                layers.push(Value::Table(capa));
            }
            let mut t = Table::new();
            for (k, v) in [("nombre", nombre), ("grupo", "mias")] {
                t.insert(k.into(), v.into());
            }
            for k in ["tamano", "pixelado"] {
                t.extend(self.ahora.tabla.get(k).map(|v| (k.to_string(), v.clone())));
            }
            t.insert("capa".into(), Value::Array(layers));
            escribir(&dir.join("fondo.toml"), &texto(&t)?)
        })();
        done.inspect_err(|_| drop(fs::remove_dir_all(&dir)))
    }

    pub fn sucio(&self) -> bool {
        self.ahora != self.guardado
    }

    /// Junta los cambios seguidos en un solo paso de deshacer. `quieto`: no se está arrastrando nada.
    pub fn asentar(&mut self, quieto: bool) {
        if self.ahora != self.visto {
            (self.visto, self.cambio) = (self.ahora.clone(), Instant::now());
        }
        if quieto && self.ahora != self.asentado && self.cambio.elapsed() >= PAUSA {
            self.ya();
        }
    }

    pub fn por_asentar(&self) -> bool {
        self.ahora != self.asentado
    }

    /// Cuánto hace del último cambio.
    pub fn hace(&self) -> Duration {
        self.cambio.elapsed()
    }

    /// Lo que siga será otro paso de deshacer.
    pub fn ya(&mut self) {
        if self.ahora != self.asentado {
            self.atras.push(std::mem::replace(&mut self.asentado, self.ahora.clone()));
            self.adelante.clear();
        }
    }

    pub fn puede(&self) -> (bool, bool) {
        (!self.atras.is_empty() || self.por_asentar(), !self.adelante.is_empty() && !self.por_asentar())
    }

    pub fn deshacer(&mut self) {
        self.ya();
        if let Some(e) = self.atras.pop() {
            self.adelante.push(std::mem::replace(&mut self.ahora, e.clone()));
            self.asentado = e;
        }
    }

    pub fn rehacer(&mut self) {
        self.ya();
        if let Some(e) = self.adelante.pop() {
            self.atras.push(std::mem::replace(&mut self.ahora, e.clone()));
            self.asentado = e;
        }
    }

    /// Escribe todo. Devuelve el nombre de la carpeta del fondo.
    pub fn guardar(&mut self) -> Result<String, String> {
        if self.nombre().trim().is_empty() {
            return Err("Ponle un nombre al fondo antes de guardarlo.".into());
        }
        for (name, code) in &self.ahora.codigos {
            escribir(&self.dir.join(name), code)?;
        }
        let file = self.dir.join("fondo.toml");
        // El editor no conserva los comentarios: la versión escrita a mano queda al lado.
        let copy = self.dir.join("fondo.antes.toml");
        if self.id.is_some() && !copy.exists() && read(&file).is_ok_and(|t| t.lines().any(|l| l.trim_start().starts_with('#'))) {
            fs::copy(&file, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
        }
        escribir(&file, &texto(&self.ahora.tabla)?)?;
        if self.id.is_none() {
            let id = libre(&fondos(), &slug(self.nombre()), "");
            let to = fondos().join(&id);
            fs::rename(&self.dir, &to).map_err(|e| format!("{}: {e}", to.display()))?;
            (self.dir, self.id) = (to, Some(id));
        }
        self.nuevos.clear();
        self.guardado = self.ahora.clone();
        Ok(self.id.clone().unwrap())
    }

    /// Sale sin guardar: quita el borrador, o lo que se trajo a un fondo que ya existía.
    pub fn descartar(&mut self) {
        if self.id.is_none() {
            let _ = fs::remove_dir_all(&self.dir);
        }
        for f in self.nuevos.drain(..) {
            let _ = if f.is_dir() { fs::remove_dir_all(&f) } else { fs::remove_file(&f) };
        }
    }
}

fn texto(tabla: &Table) -> Result<String, String> {
    toml::to_string(tabla).map_err(|e| e.to_string())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// Una carpeta de datos propia. Las pruebas que la usan van de a una: la ruta sale de una variable del proceso.
    pub struct Casa(PathBuf, #[allow(dead_code)] MutexGuard<'static, ()>);

    impl Casa {
        pub fn nueva() -> Self {
            static UNA: Mutex<()> = Mutex::new(());
            let turno = UNA.lock().unwrap_or_else(PoisonError::into_inner);
            let dir = std::env::temp_dir().join(format!("vitral-casa-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("vitral/fondos")).unwrap();
            copiar(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../piezas"), &dir.join("vitral/piezas")).unwrap();
            // SAFETY: solo cambia con el turno tomado.
            unsafe {
                std::env::set_var("XDG_DATA_HOME", &dir);
                std::env::set_var("XDG_CONFIG_HOME", &dir);
            }
            Casa(dir, turno)
        }
    }

    impl Drop for Casa {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn carga(dir: &Path) -> vitral::scene::Scene {
        vitral::scene::Scene::load(dir).unwrap()
    }

    #[test]
    fn todas_las_piezas_se_agregan_y_guardan() {
        let _casa = Casa::nueva();
        let mut d = Documento::nuevo().unwrap();
        let all = catalogo();
        assert!(all.len() >= 14 && all.iter().all(|p| !p.descripcion.is_empty() && !p.grupo.is_empty()));
        all.iter().for_each(|p| assert!(d.pieza(&p.dir).is_ok()));
        assert!(vitral::config::lista().is_empty(), "un borrador no se ve en la lista");
        d.ahora.tabla.insert("nombre".into(), "¡Mi Prueba!".into());
        let id = d.guardar().unwrap();
        assert_eq!((id.as_str(), d.sucio()), ("mi-prueba", false));
        carga(&fondos().join(&id));
        // Editarlo otra vez y salir sin guardar no toca nada.
        let before = fs::read_dir(fondos().join(&id)).unwrap().count();
        let mut again = Documento::abrir(&id).unwrap();
        assert_eq!(again.ahora, d.ahora);
        again.crear_codigo("otro", "x").unwrap();
        again.descartar();
        assert_eq!(fs::read_dir(fondos().join(&id)).unwrap().count(), before);
        // Un borrador descartado desaparece entero.
        let mut d = Documento::nuevo().unwrap();
        d.descartar();
        assert!(!d.dir.exists());
    }

    #[test]
    fn lo_que_trae_vitral_se_edita_en_una_copia() {
        let _casa = Casa::nueva();
        let from = fondos().join("traido");
        fs::create_dir_all(from.join("sub")).unwrap();
        fs::write(from.join("fondo.toml"), "nombre = \"Traído\"\n").unwrap();
        fs::write(from.join("sub/a.svg"), "x").unwrap();
        fs::write(from.join(MARCA), "").unwrap();
        let mut d = Documento::abrir("traido").unwrap();
        assert_eq!((d.nombre(), &d.id), ("Traído (mi versión)", &None));
        let id = d.guardar().unwrap();
        assert!(id == "traido-mi-version" && fondos().join(&id).join("sub/a.svg").exists() && !fondos().join(&id).join(MARCA).exists());
        assert_eq!(read(&from.join("fondo.toml")).unwrap(), "nombre = \"Traído\"\n");
        // Uno propio con comentarios conserva la versión escrita a mano.
        let own = fondos().join("mio");
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("fondo.toml"), "# nota\nnombre = \"Mío\"\n").unwrap();
        let mut d = Documento::abrir("mio").unwrap();
        d.ahora.tabla.insert("pixelado".into(), true.into());
        d.guardar().unwrap();
        assert!(read(&own.join("fondo.antes.toml")).unwrap().starts_with("# nota") && read(&own.join("fondo.toml")).unwrap().contains("pixelado = true"));
    }

    #[test]
    fn una_pieza_propia_lleva_sus_archivos_y_no_pisa_los_ajenos() {
        let _casa = Casa::nueva();
        let mut d = Documento::nuevo().unwrap();
        let name = d.crear_codigo("mio", "vec4 efecto(vec2 uv) { return vec4(uv, 0.0, 1.0); }").unwrap();
        let i = d.agregar(toml::from_str(&format!("tipo = \"efecto\"\narchivo = \"{name}\"")).unwrap());
        d.ahora.codigos.insert(name.clone(), "vec4 efecto(vec2 uv) { return vec4(1.0); }".into());
        d.guardar_pieza("Mi efecto", &[i]).unwrap();
        let p = catalogo().into_iter().find(|p| p.nombre == "Mi efecto").unwrap();
        assert!(p.grupo == "mias" && read(&p.dir.join(&name)).unwrap().contains("vec4(1.0)"), "se guarda el código como está ahora");
        // Al traerla de vuelta el código del fondo es otro: no se pisa.
        let j = d.pieza(&p.dir).unwrap();
        assert_eq!(d.capa(j).unwrap()["archivo"].as_str(), Some("mio-2.glsl"));
        // Una pieza descargada no puede sacar archivos de otra carpeta.
        fs::write(p.dir.join("fondo.toml"), "nombre = \"mala\"\n[[capa]]\ntipo = \"imagen\"\narchivo = \"../../secreto.png\"").unwrap();
        assert!(d.pieza(&p.dir).unwrap_err().contains("fuera de su carpeta"));
        d.descartar();
    }

    #[test]
    fn un_efecto_en_una_subcarpeta_se_guarda() {
        let _casa = Casa::nueva();
        let code = |n: u32| format!("vec4 efecto(vec2 uv) {{ return vec4({n}.0); }}");
        let dir = fondos().join("mio");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/x.glsl"), code(1)).unwrap();
        fs::write(dir.join("fondo.toml"), "nombre = \"Mío\"\n[[capa]]\ntipo = \"efecto\"\narchivo = \"sub/x.glsl\"").unwrap();
        let mut d = Documento::abrir("mio").unwrap();
        d.ahora.codigos.insert("sub/x.glsl".into(), code(2));
        d.guardar().unwrap();
        assert_eq!(read(&dir.join("sub/x.glsl")).unwrap(), code(2));
        d.guardar_pieza("Con carpeta", &[0]).unwrap();
        assert_eq!(read(&piezas().join("con-carpeta/sub/x.glsl")).unwrap(), code(2));
    }

    #[test]
    fn limpia_solo_lo_que_quedo_a_medias() {
        let _casa = Casa::nueva();
        let (mine, dead) = (std::process::id(), u32::MAX);
        let names = [format!(".borrador-{dead}"), format!(".recibido-{dead}-2"), format!(".recibido-{mine}"), "recibido".into()];
        names.iter().for_each(|n| fs::create_dir_all(fondos().join(n)).unwrap());
        limpiar_borradores();
        assert_eq!(names.map(|n| fondos().join(n).exists()), [false, false, true, true]);
    }

    #[test]
    fn deshacer_y_rehacer() {
        let mut d = Documento::con("/".into(), None, Table::new());
        let set = |d: &mut Documento, n: i64| drop(d.ahora.tabla.insert("n".into(), n.into()));
        for n in 1..=3 {
            set(&mut d, n);
            d.asentar(true);
        }
        assert!(d.puede().0 && d.atras.is_empty(), "cambios seguidos son un solo paso");
        d.ya();
        set(&mut d, 4);
        d.deshacer();
        assert_eq!(d.ahora.tabla["n"], Value::from(3));
        d.deshacer();
        assert!(d.ahora.tabla.is_empty() && !d.puede().0 && !d.sucio());
        d.deshacer();
        (0..3).for_each(|_| d.rehacer());
        assert_eq!((&d.ahora.tabla["n"], d.puede()), (&Value::from(4), (true, false)));
        d.deshacer();
        set(&mut d, 9);
        assert!(!d.puede().1, "un cambio nuevo borra lo rehecho");
    }

    #[test]
    fn mover_y_agrandar_cada_tipo() {
        let t = |s: &str| toml::from_str::<Table>(s).unwrap();
        let nums = |c: &Table, k: &str| numeros(c.get(k));
        let to = [200., 100., 200., 100.];
        let from = [100., 50., 100., 50.];
        assert_eq!(nums(&llevar(&t("tipo = \"imagen\""), from, to), "area"), [200., 100., 200., 100.]);
        assert_eq!(nums(&llevar(&t("tipo = \"luz\""), from, to), "centro"), [300., 150.]);
        // Centrado en 150: crece al doble y su centro queda en el centro nuevo.
        let c = llevar(&t("tipo = \"texto\"\nx = 150\ny = 50\nalto = 30"), from, to);
        assert_eq!((numero(c.get("x")), numero(c.get("alto"))), (Some(300.), Some(60.)));
        let c = llevar(&t("tipo = \"personaje\"\nx = 100\ny = 50\nancho = 100\nzona = [110, 60, 10, 10]"), from, to);
        assert_eq!((nums(&c, "zona"), numero(c.get("ancho"))), (vec![220., 120., 20., 20.], Some(200.)));
        // Solo moverlas no les cambia la dispersión.
        let c = llevar(&t("tipo = \"particulas\"\ndispersion = 5"), from, [0., 0., 100., 50.]);
        assert_eq!((nums(&c, "origen"), numero(c.get("dispersion"))), (vec![50., 25.], Some(5.)));
    }
}
