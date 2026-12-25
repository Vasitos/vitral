use std::{env, path::Path, process::ExitCode};
use vitral::{
    agregar,
    audio::Snapshot,
    compartir,
    config::{Config, es_ruta, fondo_dir, lista},
    importar::{self, Cut},
    incluidos, scene, ventana,
};

const AYUDA: &str = "\
vitral: fondos animados e interactivos

  vitral                                 muestra el fondo elegido
  vitral lista                           fondos instalados
  vitral usar <fondo>                    cambia de fondo (también el que está en pantalla)
  vitral agregar <archivo>               instala un .vitral, o crea un fondo con una imagen o un GIF
  vitral compartir <fondo> <archivo>     guarda el fondo en un solo archivo .vitral
  vitral importar <gif|carpeta de svg> <tpz> [--quitar-fondo | --quitar-huecos]
                                        prepara una animación; quita el fondo blanco
                                        de afuera, o también los huecos encerrados
  vitral foto <fondo> <png> [reposo|musica|energia|clic|x,y[,cada]] [segundos]
                                        prueba un fondo sin ponerlo; si <png> es una carpeta,
                                        guarda ahí todos los cuadros, 15 por segundo
  vitral incluidos <de> <a>              copia fondos que trae Vitral, sin tocar los tuyos

<fondo> es un nombre instalado o la ruta de una carpeta con fondo.toml.";

fn foto(fondo: &str, out: &Path, mode: &str, secs: f32) -> Result<(), String> {
    // «x,y» hace clic en ese punto del fondo; «x,y,s» lo repite cada s segundos.
    let numbers: Vec<f32> = mode.split(',').filter_map(|v| v.parse().ok()).collect();
    let at = match numbers[..] {
        [x, y] => Some(([x, y], f32::INFINITY)),
        [x, y, every] if every > 0. => Some(([x, y], every)),
        _ => None,
    };
    let (music, energetic) = match mode {
        _ if at.is_some() => (false, false),
        "reposo" | "clic" => (false, false),
        "musica" => (true, false),
        "energia" => (true, true),
        _ => return Err(format!("no conozco el modo «{mode}»")),
    };
    let scene = scene::Scene::load(&fondo_dir(fondo)?)?;
    let click = match at {
        Some(p) => Some(p),
        None => scene.hits().next().filter(|_| mode == "clic").map(|[x, y, w, h]| ([x + w / 2., y + h / 2.], f32::INFINITY)),
    };
    let audio = |beats| Snapshot::fake(music, energetic, beats);
    let all = out.is_dir();
    let mut n = 0;
    let save = |w: i32, h: i32, px| {
        n += 1;
        let size = resvg::tiny_skia::IntSize::from_wh(w as u32, h as u32).ok_or("tamaño inválido")?;
        let pix = resvg::tiny_skia::Pixmap::from_vec(px, size).ok_or("imagen inválida")?;
        pix.save_png(if all { out.join(format!("{n:04}.png")) } else { out.into() }).map_err(|e| e.to_string())
    };
    ventana::oculto(|gfx| gfx.foto(scene, audio, secs, click, all, save)).map_err(|e| e.to_string())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => ventana::run(Config::load()?).map_err(|e| e.to_string()),
        ["lista"] => {
            lista().iter().for_each(|(id, _)| println!("{id}"));
            Ok(())
        }
        ["agregar", file] => agregar::run(file.as_ref()).map(|id| println!("{id}")),
        ["compartir", fondo, out] => {
            let out = Path::new(out).with_extension(compartir::EXTENSION);
            if out.exists() {
                return Err(format!("{} ya existe", out.display()));
            }
            compartir::guardar(&fondo_dir(fondo)?, &out).map(|_| println!("{}", out.display()))
        }
        ["usar", name] => {
            let dir = fondo_dir(name)?;
            scene::Scene::load(&dir)?;
            // Una ruta relativa dejaría de servir al arrancar desde otra carpeta.
            let fondo = if es_ruta(name) { dir.canonicalize().map_err(|e| e.to_string())?.display().to_string() } else { name.into() };
            Config { fondo, ..Config::load()? }.save()
        }
        ["incluidos", from, to] => {
            incluidos::copiar(from.as_ref(), to.as_ref())?.iter().for_each(|m| eprintln!("{m}"));
            Ok(())
        }
        ["importar", gif, out, ref cut @ ..] => {
            let cut = match cut {
                [] => Cut::Nothing,
                ["--quitar-fondo"] => Cut::Outside,
                ["--quitar-huecos"] => Cut::Holes,
                _ => return Err(AYUDA.into()),
            };
            importar::run(gif.as_ref(), out.as_ref(), cut).map(|s| println!("{s}"))
        }
        ["foto", fondo, out] => foto(fondo, out.as_ref(), "reposo", 1.),
        ["foto", fondo, out, mode] => foto(fondo, out.as_ref(), mode, 1.),
        ["foto", fondo, out, mode, secs] => foto(fondo, out.as_ref(), mode, secs.parse().map_err(|_| "los segundos deben ser un número")?),
        _ => Err(AYUDA.into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
