<div align="center">

<img src="panel/vitral.svg" width="96" alt="">

# Vitral

**Fondos de pantalla animados que siguen la música y responden al ratón.**<br>
Para Linux con Wayland y para Windows. Hecho en Rust para gastar poco.

[![Descargar](https://img.shields.io/github/v/release/Vasitos/vitral?label=descargar&color=6c63ff)](https://github.com/Vasitos/vitral/releases/latest)
[![Pruebas](https://github.com/Vasitos/vitral/actions/workflows/vitral.yml/badge.svg)](https://github.com/Vasitos/vitral/actions/workflows/vitral.yml)

<img src="docs/gif/lago.gif" width="820" alt="Una aurora verde y azul se mueve sobre un lago con montañas y pinos">

</div>

## Los fondos que trae

| | |
|---|---|
| <img src="docs/gif/cometa.gif" alt="Un caballo azul con estrellas galopa de noche por un hipódromo"><br>**Cometa, carrera nocturna.** Trota en silencio, galopa con la música y salta con un clic. | <img src="docs/gif/cyberpunk.gif" alt="Un sol de neón con la hora encima y barras que se mueven con la música"><br>**Noche cyberpunk.** La hora, la fecha y barras que siguen la música. |
| <img src="docs/gif/ciudad.gif" alt="Edificios con ventanas de colores bajo la lluvia"><br>**Ciudad bajo la lluvia.** Las ventanas suben como un ecualizador. Clic en el cielo para un relámpago. | <img src="docs/gif/santuario.gif" alt="Un torii rojo frente a la luna, con pétalos y farolitos en el agua"><br>**Santuario de los pétalos.** Los farolitos siguen la música. Clic en el torii para una lluvia de pétalos. |
| <img src="docs/gif/medusas.gif" alt="Medusas que brillan en el fondo del mar"><br>**Medusas.** Cada una se enciende con una parte de la música. Clic en el agua para encenderlas todas. | <img src="docs/gif/agujero-negro.gif" alt="Un agujero negro con su disco de luz girando"><br>**Agujero negro.** El disco brilla con los graves. Clic en el centro para un destello. |

Y arriba, **Lago de aurora**: la aurora crece con la música. Clic en el cielo para estrellas fugaces y en el agua para ondas.

## Instalar

### Windows 10 y 11

1. Descarga `vitral-windows-x86_64.zip` de la [última versión](https://github.com/Vasitos/vitral/releases/latest).
2. Descomprímelo donde quieras dejarlo y abre `vitral-panel.exe`. El fondo se enciende solo la primera vez.

El programa no está firmado, así que Windows puede preguntar antes de abrirlo: «Más información» y luego «Ejecutar de
todas formas». Para que arranque con el equipo, actívalo en **Ajustes**. Para quitarlo, apaga el fondo y ese ajuste, y
borra la carpeta; tus fondos quedan en `%APPDATA%\vitral`.

### Linux

Funciona en Wayland con KDE Plasma, Hyprland, Sway y otros que tengan `wlr-layer-shell`. GNOME no lo tiene.

```bash
curl -LO https://github.com/Vasitos/vitral/releases/latest/download/vitral-linux-x86_64.tar.gz
tar -xzf vitral-linux-x86_64.tar.gz && ./Vitral/instalar.sh
```

Usa systemd, PipeWire (`pw-record`), `playerctl`, `gio`, y para elegir archivos `kdialog` o `zenity`.
`./Vitral/instalar.sh --quitar` lo desinstala.

Al actualizar se reemplazan los fondos y piezas que trae Vitral, nunca los tuyos aunque se llamen igual.

## Panel

<img src="docs/panel.png" alt="El panel de Vitral con las miniaturas de los fondos instalados">

Busca **Vitral** en el menú de aplicaciones, o abre `vitral-panel`:

- **Fondos:** cambia con un clic, crea, edita y comparte, o quita uno (va a la papelera).
- **Rendimiento:** consumo en vivo, fluidez (15, 30 o 60 cuadros), brillo, y cuándo detenerse: al jugar o cuando
  el procesador o la gráfica pasan del límite que elijas.
- **Ajustes:** música, clics, iconos, monitores y arranque con la sesión.

El panel es un programa aparte: al cerrarlo deja de gastar y el fondo sigue igual.

**Límites:** el motor puede usar como máximo medio núcleo y 512 MB de memoria (1 GB en Windows, que cuenta ahí parte de
la memoria de video). El sistema los hace cumplir aunque un fondo salga mal.

## Crear un fondo

<img src="docs/editor.png" alt="El editor con la lista de capas, la vista previa y los ajustes del fondo">

**Crear** abre el editor; el lápiz de cada tarjeta edita ese fondo. Los que trae Vitral se abren como una copia tuya.

1. **Agregar** pone una capa: tu imagen o GIF, texto, un reloj, lluvia, barras de música, confeti y más.
2. Arrástrala en la vista previa, agrándala desde las esquinas, y cambia el resto a la derecha.
3. **Probar** deja usar el fondo como en el escritorio, con la música que elijas al lado.
4. **Poner de fondo** lo guarda y lo pone.

| Tecla | Qué hace |
|---|---|
| Ctrl+Z, Ctrl+Mayús+Z | Deshacer y rehacer |
| Ctrl+S, Ctrl+D, Supr | Guardar, duplicar la capa, eliminarla |
| Flechas (con Mayús, de a 10) | Mover la capa |
| Mayús al arrastrar una esquina | Deformar, o mantener la proporción si la capa se deforma sola |

El editor no conserva los comentarios de un `fondo.toml` escrito a mano: la primera vez deja la versión
original al lado, en `fondo.antes.toml`.

## Compartir un fondo

El botón de compartir de cada tarjeta guarda el fondo en un solo archivo `.vitral`. Quien lo reciba lo abre
con **Abrir archivo** en el panel, o en Linux también con doble clic. Lleva solo lo que el fondo usa, sin tu nombre ni fechas.

Al abrir uno, Vitral rechaza lo que no sea de un fondo: programas, enlaces, rutas fuera de su carpeta, más de
1 GB descomprimido o que necesite más memoria que la del motor (512 MB). Comparte solo arte que
puedas compartir.

## Agregar cosas al editor

**Una pieza** es una carpeta en `~/.local/share/vitral/piezas/` (en Windows, `%APPDATA%\vitral\piezas`) con el mismo formato que un fondo, y aparece sola
en «Agregar». El botón de la pieza de rompecabezas guarda como pieza la capa elegida. A mano, el `fondo.toml` puede
llevar además `descripcion` y `grupo` (`fondos`, `clima`, `musica`, `interactivo`, `texto` o `mias`). Al usarla se
copia al fondo, así que cambiar la pieza después no lo daña.

**Un efecto** es un archivo `.glsl` que calcula el color de cada punto. «Efecto con código» abre uno de ejemplo
y muestra los cambios y los errores mientras escribes:

```glsl
uniform float velocidad; // 0..3 = 1 Velocidad
uniform vec3 tinte;      // color = 0.55 0.45 1.0 Color

vec4 efecto(vec2 uv) {   // uv va de 0 a 1; devuelve color y opacidad
    return vec4(tinte, graves * (0.5 + 0.5 * sin(uv.x * 9.0 + tiempo * velocidad)));
}
```

Cada `uniform` con ese comentario (mínimo..máximo = valor y nombre) sale como un control en el editor. Ya vienen dados
`tiempo`, `tamano`, `graves`, `medios`, `agudos`, `volumen`, `golpe`, `bandas[16]` y `pulso` (segundos desde la
última señal). Un efecto no puede leer archivos ni ejecutar programas, pero uno mal hecho sí puede cargar la gráfica:
usa solo piezas de gente en la que confíes.

## Usar desde la terminal

```
vitral lista              fondos instalados
vitral usar <fondo>       cambia de fondo al momento
vitral agregar foto.jpg   crea un fondo con una imagen o un GIF, o instala un .vitral
vitral compartir <fondo> x.vitral   guarda un fondo en un solo archivo
vitral foto <fondo> x.png musica    prueba un fondo sin ponerlo
```

Los ajustes están en `~/.config/vitral/config.toml` (en Windows, `%APPDATA%\vitral\config.toml`) y se aplican al guardar:

| Ajuste | Por defecto | Qué hace |
|---|---|---|
| `fondo` | `"lago"` | Nombre de la carpeta del fondo |
| `fps` | `30` | Cuadros por segundo como máximo, de 5 a 60 |
| `brillo` | `1.0` | De 0.2 a 1.0 |
| `pausar_en_juegos` | `true` | Se detiene con algo a pantalla completa (en Linux, solo en Plasma) |
| `pausar_con_carga` | `true` | Se detiene cuando el equipo está ocupado y vuelve solo cuando se desocupa |
| `limite_cpu`, `limite_gpu` | `85` | Desde qué porcentaje se detiene, de 20 a 100 |
| `musica`, `clics`, `iconos` | `true` | Reaccionar a la música, a los clics, y mostrar los iconos (este solo en Linux) |
| `monitores_apagados` | `[]` | Por ejemplo `["DP-3"]`, o `["DISPLAY2"]` en Windows |

En Linux los iconos salen de `~/Desktop`, en el monitor de la posición 0,0; doble clic para abrir. En Windows los sigue
mostrando Windows, y un clic en un icono también le llega al fondo.

El uso de la gráfica se mide en NVIDIA, y en Linux también en AMD.

Con `pausar_con_carga`, Vitral mide cada 2 segundos. Se detiene tras 2 medidas altas seguidas y vuelve
tras 3 que estén 10 puntos por debajo del límite, así no parpadea. Detenido no dibuja ni escucha la música.
Un clic en el fondo lo despierta 30 segundos, salvo que haya algo a pantalla completa.

## El formato por dentro

El editor escribe este archivo, y también se puede escribir a mano. Crea `~/.local/share/vitral/fondos/<nombre>/fondo.toml` (en Windows, `%APPDATA%\vitral\fondos`). Al guardarlo, Vitral recarga solo.
Las imágenes pueden ser PNG, SVG, `.tpz` (animaciones, desde un GIF) o `.tira` (un PNG con cuadros cuadrados en fila).
Con `pixelado = true` al inicio del archivo, el pixel art se agranda sin suavizarse:

```bash
vitral importar baile.gif baile.tpz --quitar-huecos
vitral importar cuadros/ baile.tpz      # una carpeta de SVG, un cuadro cada uno
```

```toml
nombre = "Mi fondo"
tamano = [1920, 1080]        # lienzo; se adapta a cada pantalla

[[capa]]                     # las capas se dibujan en orden
tipo = "imagen"
archivo = "fondo.png"

[[capa]]
tipo = "personaje"
x = 300
y = 200
ancho = 1300
zona = [770, 250, 380, 650]  # dónde se le hace clic: x, y, ancho, alto
estado = [
  { cuando = "reposo", archivo = "quieta.tpz" },
  { cuando = "musica", archivo = "baile.tpz", golpes = 2 },  # una vuelta cada 2 golpes
  { cuando = "clic", archivo = "saludo.tpz" },
]
```

| `tipo` | Qué hace | Campos |
|---|---|---|
| `imagen` | Imagen o animación | `archivo`, `area`, `sumar` (como luz), `base`, `fuerza`, `con`, `correr` (píxeles por segundo, se repite sin fin), `salto` y `latir` (con cada golpe), `flotar` (píxeles y segundos), `giro`, `girar` (grados por segundo), `desde_nivel` |
| `efecto` | Código GLSL | `archivo`, `area`, `ajustes` (un valor por `uniform`), `sumar`, `base`, `fuerza`, `con`, `evento`, `desde_nivel` |
| `texto` | Texto, fecha u hora | `texto`, `reloj` (`texto` es un formato de `strftime`), `x`, `y`, `alto`, `alinear`, `color`, `letra`, `grosor`, `borde`, `latir`, `base`, `fuerza`, `con`, `desde_nivel` |
| `luz` | Resplandor | `centro`, `radio`, `color`, `base`, `fuerza`, `con`, `desde_nivel` |
| `personaje` | Animaciones por estado | `x`, `y`, `ancho`, `zona`, `rebote`, `vaiven`, `emite`, `baja_cada`, `mareo`, `estado` |
| `objeto` | Algo que salta al hacerle clic y pasa a su imagen siguiente | `archivos`, `area`, `giro`, `salto`, `emite` |
| `particulas` | Notas, chispas, etc. | `archivos`, `origen`, `dispersion`, `por_segundo`, `siempre` (también en silencio), `por_golpe`, `vida`, `velocidad`, `angulo`, `abanico`, `gravedad`, `vaiven`, `tamano` (alto), `colores`, `seguir`, `evento`, `por_evento`, `retraso`, `dura` |
| `carrera` | Corredoras que compiten; una carpeta por cada una | `carpeta`, `corredores`, `carriles`, `escala`, `velocidad`, `largo`, `salida`, `meta`, `sombra`, `polvo`, `animo`, `tablero`, `tablero_en`, `emite`. Cada carpeta lleva las tiras `espera`, `lista`, `correr`, `sprint`, `habilidad`, `tropiezo`, `victoria`, `saludo`, `cansada` y `llanto` |
| `boton` | Zona con acción | `zona`, `accion`: `pausar-musica` o `siguiente-cancion`, `emite` |

- Cualquier capa acepta `nombre` (el que muestra el editor) y `oculta = true`.
- `cuando`: `reposo` (obligatorio), `encima`, `musica`, `energia`, `clic`. Repetir uno alterna entre ellos.
- `emite = "algo"` avisa al hacer clic. Responden los estados `clic` y las partículas que tengan `evento = "algo"`.
- `sostener`: segundos que un estado se queda en su último cuadro; `repetir`: vueltas que da.
- `nivel`: el estado solo vale en ese nivel (se empieza en 0). Varios `clic` con el mismo `evento` y
  `nivel` se encadenan en orden, y `pasa_a = [6, 7]` lleva a otro nivel, al azar si hay varios.
- `cuando = "entrar"`: lo que hace solo al llegar a su `nivel`. No se puede interrumpir.
- `con`: `graves`, `medios`, `agudos`, `volumen`, `golpe` o `vela`. La opacidad es `base + fuerza × valor`.

## Desarrollo

Compilar e instalar desde el código, en Linux (hace falta Rust; el fondo `cometa` se dibuja con `python3`):

```bash
git clone https://github.com/Vasitos/vitral && cd vitral && ./instalar.sh
```

- `cargo test --workspace` corre las pruebas. El diseño está en [docs/diseno.md](docs/diseno.md).
- Para que el editor muestre un campo nuevo del motor, agrégalo a la lista de su capa en `panel/src/campos.rs`.
- `docs/gifs.sh` vuelve a hacer los GIF de esta página.
- Los fondos que no puedas publicar van en `propios/`: git no los sube, y `instalar.sh` también los instala.
- **Publicar una versión:** sube `version` en `Cargo.toml`. Al llegar a `main`, GitHub Actions prueba, compila para Linux y
  Windows, y crea el tag y la release.

## Licencia

[GPL-3.0](LICENSE): puedes usarlo, cambiarlo y compartirlo. Si compartes una versión tuya, tiene que llevar esta misma
licencia y su código.
