#!/bin/sh
# Instala Vitral para tu usuario y lo arranca con la sesión.  instalar.sh --quitar  lo desinstala.
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin/vitral"
motor="$HOME/.local/lib/vitral/motor"
panel="$HOME/.local/bin/vitral-panel"
datos="${XDG_DATA_HOME:-$HOME/.local/share}"
ajustes="${XDG_CONFIG_HOME:-$HOME/.config}"
fondos="$datos/vitral/fondos"
menu="$datos/applications/vitral.desktop"
icono="$datos/icons/hicolor/scalable/apps/vitral.svg"
tipo="$datos/mime/packages/vitral.xml"
servicio="$ajustes/systemd/user/vitral.service"

# Que el menú, los iconos y los archivos .vitral se vean sin cerrar la sesión.
refrescar() {
  for orden in "update-mime-database $datos/mime" "update-desktop-database $datos/applications" kbuildsycoca6; do
    if command -v "${orden%% *}" > /dev/null; then $orden > /dev/null 2>&1 || true; fi
  done
  # Plasma solo busca iconos nuevos cuando se le avisa.
  gdbus emit --session --object-path /KIconLoader --signal org.kde.KIconLoader.iconChanged 0 2> /dev/null || true
}

if [ "${1:-}" = --quitar ]; then
  systemctl --user disable --now vitral.service || true
  rm -f "$bin" "$motor" "$panel" "$menu" "$icono" "$tipo" "$servicio"
  systemctl --user daemon-reload
  refrescar
  echo "Listo. Tus fondos y piezas siguen en $datos/vitral"
  exit
fi

# Lo que se descarga ya trae los programas; desde el código hay que compilarlos.
programas=programas
if [ ! -d "$programas" ]; then
  # Con poca prioridad: compilar no debe trabar lo que estés haciendo.
  nice -n 10 cargo build --release --workspace
  programas=target/release
fi

# Antes se llamaba tapiz: se lleva lo tuyo al nombre nuevo y se quita el programa viejo.
if [ -e "$ajustes/systemd/user/tapiz.service" ]; then
  systemctl --user disable --now tapiz.service || true
  rm -f "$ajustes/systemd/user/tapiz.service" "$HOME/.local/bin/tapiz" "$HOME/.local/bin/tapiz-panel" \
    "$datos/applications/tapiz-panel.desktop" "$datos/icons/hicolor/scalable/apps/tapiz-panel.svg"
fi
for d in "$datos" "$ajustes" "${XDG_CACHE_HOME:-$HOME/.cache}"; do
  if [ -d "$d/tapiz" ] && [ ! -e "$d/vitral" ]; then mv "$d/tapiz" "$d/vitral"; fi
done

mkdir -p "$fondos" "$(dirname "$servicio")" "$(dirname "$menu")"
# El programa se llama «motor» y «vitral» lo enlaza: con «vitral» en su nombre, el buscador de Plasma muestra
# el fondo como una ventana más de la app.
install -Dm755 "$programas/vitral" "$motor"
mkdir -p "$(dirname "$bin")"
ln -sf "$motor" "$bin"
install -Dm755 "$programas/vitral-panel" "$panel"
install -Dm644 panel/vitral.svg "$icono"
install -Dm644 panel/vitral.xml "$tipo"
# Con la ruta completa: el menú puede no conocer ~/.local/bin.
sed "s|^Exec=.*|Exec=\"$panel\" %f|" panel/vitral.desktop > "$menu"
refrescar
# Este fondo se dibuja la primera vez: sus imágenes no están en git.
[ -e fondos/cometa/salto.tpz ] || python3 fondos/cometa/dibujar.py "$bin"
# Los que trae Vitral llevan una marca: el editor los abre como copia, porque aquí se vuelven a poner.
"$bin" incluidos fondos "$fondos"
"$bin" incluidos piezas "$datos/vitral/piezas"
# `propios/` es para fondos que no se pueden publicar: no se sube a git.
[ ! -x propios/preparar.sh ] || VITRAL="$bin" propios/preparar.sh
[ ! -d propios ] || "$bin" incluidos propios "$fondos"
cp vitral.service "$servicio"
systemctl --user daemon-reload
systemctl --user enable vitral.service
systemctl --user restart vitral.service
sleep 3
if ! systemctl --user is-active --quiet vitral.service; then
  echo "Vitral quedó instalado, pero el fondo no arrancó. El motivo: journalctl --user -u vitral.service -n 20" >&2
  exit 1
fi
echo "Listo: Vitral está en pantalla y arrancará con tu sesión. En el menú de aplicaciones, «Vitral» abre el panel."
