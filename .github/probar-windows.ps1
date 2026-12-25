# Abre Vitral como lo haría una persona y toma capturas. El equipo de pruebas no tiene tarjeta gráfica: usa Mesa.
$ErrorActionPreference = 'Stop'
$salida = New-Item -ItemType Directory -Force capturas
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Captura($nombre) {
  $r = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $img = New-Object System.Drawing.Bitmap $r.Width, $r.Height
  [System.Drawing.Graphics]::FromImage($img).CopyFromScreen($r.Location, [System.Drawing.Point]::Empty, $r.Size)
  $img.Save("$salida/$nombre.png")
  return $img
}

Invoke-WebRequest 'https://github.com/pal1000/mesa-dist-win/releases/download/26.3.3/mesa3d-26.3.3-release-msvc.7z' -OutFile mesa.7z
if ((Get-FileHash mesa.7z).Hash -ne '13e1eac06eae95235d9fc539479e76249aae620073db2a9f3724c25a4d92f48c') { throw 'Mesa no es la esperada' }
7z x mesa.7z -omesa | Out-Null
7z x vitral-windows-x86_64.zip | Out-Null
Copy-Item mesa/x64/opengl32.dll, mesa/x64/libgallium_wgl.dll Vitral
$env:GALLIUM_DRIVER = 'llvmpipe'

(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 2
$antes = Captura 'antes'

# La primera vez, el panel copia los fondos y enciende el motor.
$panel = Start-Process Vitral/vitral-panel.exe -PassThru
Start-Sleep 25
Captura 'panel' | Out-Null
if ($panel.HasExited) { throw 'El panel se cerró solo' }
Get-Content "$env:TEMP/vitral.estado"
if (-not (Get-Process vitral -ErrorAction SilentlyContinue)) { throw 'El fondo no quedó encendido' }
$n = (Get-ChildItem "$env:APPDATA/vitral/fondos").Count
if ($n -ne 7) { throw "Se copiaron $n fondos y son 7" }

(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 6
$despues = Captura 'fondo'
$puntos = 0
for ($x = 10; $x -lt $antes.Width; $x += 40) { for ($y = 10; $y -lt $antes.Height - 60; $y += 40) {
  if ($antes.GetPixel($x, $y) -ne $despues.GetPixel($x, $y)) { $puntos++ }
} }
"Cambiaron $puntos puntos del escritorio"

# Cambiar de fondo con el motor encendido, y un clic en medio del escritorio.
& Vitral/vitral.exe usar agujero-negro
Start-Sleep 6
Add-Type -Name Raton -Namespace Prueba -MemberDefinition '
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, System.UIntPtr e);'
[Prueba.Raton]::SetCursorPos($antes.Width / 2, $antes.Height / 4) | Out-Null
[Prueba.Raton]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 80
[Prueba.Raton]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep 2
Captura 'cambio' | Out-Null

# Dos motores a la vez no, y el aviso del panel lo apaga.
& Vitral/vitral.exe
if ($LASTEXITCODE -eq 0) { throw 'Se encendió dos veces' }
if (@(Get-Process vitral).Count -ne 1) { throw 'El fondo se cerró solo' }
[System.Threading.EventWaitHandle]::OpenExisting('Local\VitralEncendido').Set() | Out-Null
Start-Sleep 3
if (Get-Process vitral -ErrorAction SilentlyContinue) { throw 'El fondo no se apagó' }

foreach ($f in Get-ChildItem Vitral/fondos) {
  & Vitral/vitral.exe foto $f.Name "$salida/$($f.Name).png" musica 1
  if ($LASTEXITCODE) { throw "No se pudo dibujar $($f.Name)" }
}
if ($puntos -lt 100) { throw 'El fondo no se ve en el escritorio' }
