# Installs Vitral as a person would, uses it and takes screenshots. The test machine has no graphics card: it uses Mesa.
$ErrorActionPreference = 'Stop'
$out = New-Item -ItemType Directory -Force screenshots
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Screenshot($name) {
  $r = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $img = New-Object System.Drawing.Bitmap $r.Width, $r.Height
  [System.Drawing.Graphics]::FromImage($img).CopyFromScreen($r.Location, [System.Drawing.Point]::Empty, $r.Size)
  $img.Save("$out/$name.png")
  return $img
}
function Run($program, $arguments) {
  $p = Start-Process $program $arguments -PassThru
  # Without this, the exit code is lost.
  $p.Handle | Out-Null
  # Not -Wait: it would also wait for the wallpaper the installer leaves on.
  if (-not $p.WaitForExit(120000)) { throw "$program $arguments did not end" }
  if ($p.ExitCode) { throw "$program $arguments ended with $($p.ExitCode)" }
}

Invoke-WebRequest 'https://github.com/pal1000/mesa-dist-win/releases/download/26.3.3/mesa3d-26.3.3-release-msvc.7z' -OutFile mesa.7z
if ((Get-FileHash mesa.7z).Hash -ne '13e1eac06eae95235d9fc539479e76249aae620073db2a9f3724c25a4d92f48c') { throw 'This is not the expected Mesa' }
7z x mesa.7z -omesa | Out-Null
$env:GALLIUM_DRIVER = 'llvmpipe'

(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 2
$before = Screenshot 'before'

# The .exe turns the wallpaper on by itself, but without Mesa it could not draw: here it goes in first.
$app = "$env:LOCALAPPDATA/Programs/Vitral"
New-Item -ItemType Directory -Force $app | Out-Null
Copy-Item mesa/x64/opengl32.dll, mesa/x64/libgallium_wgl.dll $app
Run ./vitral-windows-x86_64.exe '/VERYSILENT /SUPPRESSMSGBOXES /LOG=setup.log'
if (-not (Test-Path "$([Environment]::GetFolderPath('Programs'))/Vitral.lnk")) { throw 'It is not in the Start menu' }
Start-Sleep 20
$panel = Start-Process "$app/vitral-panel.exe" -PassThru
Start-Sleep 15
Screenshot 'panel' | Out-Null
if ($panel.HasExited) { throw 'The panel closed by itself' }
Get-Content "$env:TEMP/vitral.status"
if (-not (Get-Process vitral -ErrorAction SilentlyContinue)) { throw 'The wallpaper is not on' }
foreach ($c in @(@('wallpapers', 6), @('pieces', 14))) {
  $n = (Get-ChildItem "$env:APPDATA/vitral/$($c[0])").Count
  if ($n -ne $c[1]) { throw "$n $($c[0]) were copied, and there are $($c[1])" }
}

(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 6
$after = Screenshot 'wallpaper'
$points = 0
for ($x = 10; $x -lt $before.Width; $x += 40) { for ($y = 10; $y -lt $before.Height - 60; $y += 40) {
  if ($before.GetPixel($x, $y) -ne $after.GetPixel($x, $y)) { $points++ }
} }
"$points points of the desktop changed"

# Another wallpaper with the engine on, and a click in the middle of the desktop.
$env:VITRAL_GALLERY = 'file:///' + ((Resolve-Path gallery).Path -replace '\\', '/')
if ((& $app/vitral.exe get silk) -ne 'silk') { throw 'The gallery does not install' }
& $app/vitral.exe use crimson-field
Start-Sleep 6
Add-Type -Name Mouse -Namespace Test -MemberDefinition '
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, System.UIntPtr e);'
[Test.Mouse]::SetCursorPos($before.Width / 2, $before.Height / 4) | Out-Null
[Test.Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 80
[Test.Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep 2
Screenshot 'change' | Out-Null

# The icon next to the clock brings back the minimized panel, and opens it if it was closed.
Add-Type -Name Win -Namespace Test -MemberDefinition '
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindow(string kind, string title);
  [DllImport("user32.dll")] public static extern System.IntPtr SendMessage(System.IntPtr w, uint m, System.IntPtr a, System.IntPtr b);
  [DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr w);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
  [StructLayout(LayoutKind.Sequential)] public struct Id { public uint size; public System.IntPtr window; public uint id; public System.Guid guid; }
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int left, top, right, bottom; }
  [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect(ref Id id, out Rect place);'
function Press($keys) {
  $keys | ForEach-Object { [Test.Win]::keybd_event($_, 0, 0, [UIntPtr]::Zero) }
  $keys | ForEach-Object { [Test.Win]::keybd_event($_, 0, 2, [UIntPtr]::Zero) }
  Start-Sleep 1
}
# Windows keeps the new icons behind an arrow: Windows+B goes there and Enter opens it.
function Click-Icon($name) {
  $icon = [Test.Win]::FindWindow('tray_icon_app', [NullString]::Value)
  if ($icon -eq [IntPtr]::Zero) { throw 'There is no icon next to the clock' }
  Press 0x5B, 0x42
  Press 0x0D
  Screenshot $name | Out-Null
  $place = New-Object Test.Win+Rect
  $found = 0..3 | Where-Object {
    $id = New-Object Test.Win+Id
    $id.size = [Runtime.InteropServices.Marshal]::SizeOf($id); $id.window = $icon; $id.id = $_
    [Test.Win]::Shell_NotifyIconGetRect([ref]$id, [ref]$place) -eq 0
  } | Select-Object -First 1
  if ($null -eq $found) { throw 'Windows does not know where the icon is' }
  "The icon is at $($place.left), $($place.top)"
  if ([Environment]::OSVersion.Version.Build -lt 22000) {
    [Test.Mouse]::SetCursorPos(($place.left + $place.right) / 2, ($place.top + $place.bottom) / 2) | Out-Null
    Start-Sleep 1
    [Test.Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 80
    [Test.Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  } else {
    # Here the arrow does not open with the keyboard. This is what Windows sends on a click.
    Press 0x1B
    [Test.Win]::SendMessage($icon, 6002, [IntPtr]::Zero, [IntPtr]0x202) | Out-Null
  }
  Start-Sleep 5
}
$window = [Test.Win]::FindWindow('Window Class', 'Vitral')
if (-not [Test.Win]::IsIconic($window)) { throw 'The panel was not minimized' }
Click-Icon 'icon'
if ([Test.Win]::IsIconic($window)) { throw 'The icon did not bring the panel back' }
if (@(Get-Process vitral-panel).Count -ne 1) { throw 'The icon opened a second panel' }
Screenshot 'back' | Out-Null
Stop-Process $panel
Start-Sleep 1
Click-Icon 'icon-again'
$panel = Get-Process vitral-panel -ErrorAction SilentlyContinue
if (-not $panel) { throw 'The icon did not open the panel' }

# Never two engines at once, and the panel's signal turns it off.
& $app/vitral.exe
if ($LASTEXITCODE -eq 0) { throw 'It turned on twice' }
if (@(Get-Process vitral).Count -ne 1) { throw 'The wallpaper closed by itself' }
New-Item (Join-Path ([IO.Path]::GetTempPath()) vitral.stop) | Out-Null
Start-Sleep 3
if (Get-Process vitral -ErrorAction SilentlyContinue) { throw 'The wallpaper did not turn off' }
if ($panel.HasExited) { throw 'Turning off the wallpaper closed the panel' }

foreach ($f in Get-ChildItem $app/wallpapers) {
  & $app/vitral.exe snapshot $f.Name "$out/$($f.Name).png" music 1
  if ($LASTEXITCODE) { throw "Could not draw $($f.Name)" }
}
if ($points -lt 100) { throw 'The wallpaper is not visible on the desktop' }

# Installing on top, with everything open, updates it and turns the wallpaper back on.
Run "$app/vitral-panel.exe" '--background'
Start-Sleep 4
$old = (Get-Process vitral).Id
Run ./vitral-windows-x86_64.exe '/VERYSILENT /SUPPRESSMSGBOXES /LOG=update.log'
Start-Sleep 5
if ((Get-Process vitral -ErrorAction SilentlyContinue).Id -eq $old) { throw 'Updating left the old wallpaper on' }
if (-not (Get-Process vitral -ErrorAction SilentlyContinue)) { throw 'After updating, the wallpaper is off' }
Run "$app/unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES'
Start-Sleep 3
if (Get-Process vitral -ErrorAction SilentlyContinue) { throw 'After uninstalling, the wallpaper is still on' }
if (Test-Path "$app/vitral.exe") { throw 'The .exe left the program behind' }

# The .msi, for every user.
$msi = (Resolve-Path vitral-windows-x86_64.msi).Path
Run msiexec "/i `"$msi`" /qn /l*v msi.log"
$app = "$env:ProgramFiles/Vitral"
if ((& $app/vitral.exe list).Count -ne 12) { throw 'The .msi did not bring the wallpapers' }
if (-not (Test-Path "$env:ProgramData/Microsoft/Windows/Start Menu/Programs/Vitral.lnk")) { throw 'The .msi is not in the Start menu' }
Copy-Item mesa/x64/opengl32.dll, mesa/x64/libgallium_wgl.dll $app
Run "$app/vitral-panel.exe" '--background'
Start-Sleep 3
if (-not (Get-Process vitral -ErrorAction SilentlyContinue)) { throw 'The wallpaper of the .msi did not turn on' }
Run msiexec "/x `"$msi`" /qn"
if (Get-Process vitral -ErrorAction SilentlyContinue) { throw 'After removing the .msi, the wallpaper is still on' }
if (Test-Path "$app/vitral.exe") { throw 'The .msi left the program behind' }
if (-not (Test-Path "$env:APPDATA/vitral/wallpapers/moonlit-pier")) { throw 'Uninstalling deleted the person''s wallpapers' }
if (Test-Path "$app/portable") { throw 'The .msi installed the portable version' }

# The .zip keeps everything in its own folder.
Rename-Item "$env:APPDATA/vitral" vitral-before
Expand-Archive vitral-windows-x86_64.zip unzipped
$app = "$PWD/unzipped/Vitral"
Copy-Item mesa/x64/opengl32.dll, mesa/x64/libgallium_wgl.dll $app
Run "$app/vitral-panel.exe" '--background'
Start-Sleep 4
if (-not (Get-Process vitral -ErrorAction SilentlyContinue)) { throw 'The wallpaper of the .zip did not turn on' }
if (-not (Test-Path "$app/portable/vitral/wallpapers/moonlit-pier")) { throw 'The .zip did not keep the wallpapers in its folder' }
if (Test-Path "$env:APPDATA/vitral") { throw 'The .zip left files in the person''s folder' }
Get-Process vitral | Stop-Process
