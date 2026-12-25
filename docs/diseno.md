# Vitral: diseño

Motor de fondos animados e interactivos para Linux (Wayland) y Windows, en Rust y liviano.
Aprobado el 2026-12-24.

**Objetivo:** un motor genérico donde cada fondo es una carpeta con `fondo.toml` e imágenes.
La idea es ir sumando más sin tocar el código.

**Decisiones**
- Superficie `wlr-layer-shell` por monitor, sin plugins de Plasma. En la capa de fondo, salvo en KDE:
  ahí va una más arriba, porque Plasma sube su escritorio al hacerle clic y taparía a Vitral.
- Los iconos de `~/Desktop` los dibuja Vitral, porque la superficie tapa los de Plasma.
- Solo las zonas interactivas e iconos reciben el ratón; el resto pasa al escritorio.
- OpenGL ES con animaciones comprimidas en BC3 (`.tpz`), 30 fps por defecto.
- No dibuja en los monitores tapados: en Plasma pregunta por las ventanas, en otros se detiene solo.
- Audio: `pw-record` sobre la salida del sistema, nunca el micrófono.
- El panel (`vitral-panel`, egui) es otro proceso, para que el motor no cargue con una interfaz.
  Solo se hablan por `config.toml` y systemd. Toma los colores y la letra de Plasma.
- Los ajustes se aplican sin reiniciar; si el archivo está mal, el motor sigue con los anteriores.
- `vitral.service` pone topes de procesador y memoria. Un GIF no puede pasar de 128 MB de video.
- Lo que se abre desde los iconos va en su propio `systemd-run --scope`: los topes no lo alcanzan.
- Un fondo no puede ejecutar comandos: solo las acciones fijas del motor.

**Editor (2026-12-25)**
- Trabaja sobre el mismo `fondo.toml` que lee el motor: no hay otro formato, y lo escrito a mano también se edita.
- La vista previa es el motor de verdad (`Scene` y `Gfx`) dentro de la ventana, no una imitación.
- Una sola forma de extender, la pieza: una carpeta igual a un fondo. Al usarla se copia, para que el fondo no
  dependa de ella.
- Los efectos declaran sus controles en comentarios junto a cada `uniform`, sin un archivo aparte.
- Un borrador vive en una carpeta oculta y solo aparece al guardar. Lo que trae Vitral lleva la marca `.incluido`
  y se edita en una copia, porque el instalador lo vuelve a escribir.

**Compartir (2026-12-25)**
- Un `.vitral` es un `tar.gz` con `fondo.toml` y solo los archivos que nombra.
- Viene de cualquiera: se desempaca en una carpeta oculta, con lista de tipos permitidos y tope de tamaño, y solo
  aparece si el motor lo puede cargar.

**Windows (2026-12-25)**
- El motor y el dibujo son los mismos. Cambian la ventana (`src/ventana_windows.rs`), lo que se le pide al sistema
  (`src/windows.rs`) y las acciones del panel (`panel/src/so_windows.rs`, a la par de `so_linux.rs`).
- El fondo es una ventana dentro del escritorio, detrás de los iconos, que los sigue mostrando Windows. Ahí no llega el
  ratón: el motor mira dónde está el cursor y si debajo se ve el escritorio.
- Audio: se graba la salida de sonido (WASAPI), nunca el micrófono. Los topes los pone un «job object».
- El motor es un programa de consola, así que lo abre el panel sin ventana, también al iniciar la sesión.

**Alternativas descartadas:** scripts en los fondos (habría que aislarlos y gastan más), bibliotecas `.so` como
extensión (podrían hacer cualquier cosa en tu equipo), plugin QML de Plasma (vive dentro de plasmashell),
video en bucle (no reacciona), wgpu (más memoria para lo mismo).

**Fuera de alcance por ahora:** tienda, fondos de Wallpaper Engine, X11, GNOME
(no tiene layer-shell), un fondo distinto por monitor.
