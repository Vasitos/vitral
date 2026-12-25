//! El fondo en Windows: una ventana por monitor detrás de los iconos del escritorio, con OpenGL 3.3.
use crate::{
    audio::Listener,
    carga::{Guard, Meter, Reason},
    config::{Aviso, Config, config_file, fondo_dir},
    gfx::{Gfx, View},
    scene::{Action, Scene, stamp},
    windows::{Turno, ancho, limitar},
};
use std::{
    ffi::{CString, c_void},
    mem::{size_of, transmute, zeroed},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        Gdi::{EnumDisplayMonitors, GetDC, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW, ScreenToClient, ValidateRect},
        OpenGL::{
            ChoosePixelFormat, HGLRC, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW, PFD_SUPPORT_OPENGL, PIXELFORMATDESCRIPTOR, SetPixelFormat, SwapBuffers,
            wglCreateContext, wglDeleteContext, wglGetProcAddress, wglMakeCurrent,
        },
    },
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW},
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
        Input::KeyboardAndMouse::{GetAsyncKeyState, KEYEVENTF_KEYUP, VK_LBUTTON, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, keybd_event},
        Shell::{QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
        WindowsAndMessaging::*,
    },
};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Lo que alcanza para ver completa la reacción más larga a un clic.
const AWAKE: Duration = Duration::from_secs(30);
/// Una ventana maximizada deja ver solo la barra de tareas.
const ENOUGH: f32 = 0.9;
/// El controlador de video cuenta aquí parte de su memoria: por eso es más que en Linux.
const MEMORIA: u64 = 1 << 30;

unsafe extern "system" fn atender(w: HWND, msg: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            // Se dibuja al ritmo del motor, no cuando Windows lo pide.
            WM_PAINT => {
                ValidateRect(w, null());
                0
            }
            WM_ERASEBKGND => 1,
            // Nunca le quita el ratón al escritorio.
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            _ => DefWindowProcW(w, msg, a, b),
        }
    }
}

fn crear(style: WINDOW_STYLE, extra: WINDOW_EX_STYLE) -> Res<HWND> {
    let name = ancho("VitralFondo");
    // SAFETY: los textos viven durante las llamadas.
    let w = unsafe {
        let module = GetModuleHandleW(null());
        // Registrarla otra vez falla sin consecuencias.
        RegisterClassW(&WNDCLASSW { style: CS_OWNDC, lpfnWndProc: Some(atender), hInstance: module, lpszClassName: name.as_ptr(), ..zeroed() });
        CreateWindowExW(extra, name.as_ptr(), name.as_ptr(), style, 0, 0, 16, 16, null_mut(), null_mut(), module, null())
    };
    if w.is_null() { Err("Windows no dejó crear la ventana del fondo".into()) } else { Ok(w) }
}

/// Todas las ventanas usan el mismo formato, para compartir un solo contexto.
fn formato(dc: HDC) -> Res<()> {
    let want = PIXELFORMATDESCRIPTOR {
        nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16,
        nVersion: 1,
        dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
        cColorBits: 32,
        // SAFETY: son números; en cero significa «me da igual».
        ..unsafe { zeroed() }
    };
    let ok = unsafe { SetPixelFormat(dc, ChoosePixelFormat(dc, &want), &want) } != 0;
    if ok { Ok(()) } else { Err("la tarjeta gráfica no ofrece OpenGL".into()) }
}

/// Un contexto de OpenGL con su propia ventana invisible: sobrevive aunque se cierren las de los monitores.
struct Gl {
    window: HWND,
    context: HGLRC,
}

impl Drop for Gl {
    fn drop(&mut self) {
        unsafe {
            wglMakeCurrent(null_mut(), null_mut());
            wglDeleteContext(self.context);
            DestroyWindow(self.window);
        }
    }
}

impl Gl {
    fn new() -> Res<(Self, Gfx)> {
        let window = crear(WS_POPUP, 0)?;
        // SAFETY: firmas de wglext.h; los punteros se comprueban antes de usarlos.
        unsafe {
            let dc = GetDC(window);
            formato(dc)?;
            // Hace falta un contexto cualquiera para pedir uno moderno.
            let first = wglCreateContext(dc);
            wglMakeCurrent(dc, first);
            type Create = unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC;
            let create = wglGetProcAddress(c"wglCreateContextAttribsARB".as_ptr().cast());
            // Versión 3.3 (0x2091 y 0x2092), perfil principal (0x9126).
            let want = [0x2091, 3, 0x2092, 3, 0x9126, 1, 0];
            let context = create.map_or(null_mut(), |f| transmute::<_, Create>(f)(dc, null_mut(), want.as_ptr()));
            wglMakeCurrent(null_mut(), null_mut());
            wglDeleteContext(first);
            let gl = Gl { window, context };
            if context.is_null() || wglMakeCurrent(dc, context) == 0 {
                return Err("la tarjeta gráfica no ofrece OpenGL 3.3; prueba actualizando su controlador".into());
            }
            // El ritmo lo marca el motor, así SwapBuffers nunca se queda esperando.
            if let Some(f) = wglGetProcAddress(c"wglSwapIntervalEXT".as_ptr().cast()) {
                transmute::<_, unsafe extern "system" fn(i32) -> i32>(f)(0);
            }
            let library = LoadLibraryW(ancho("opengl32.dll").as_ptr());
            let load = |name: &str| -> *const c_void {
                let name = CString::new(name).unwrap_or_default();
                // Las funciones viejas solo están en la biblioteca, y algunos controladores responden 1, 2, 3 o -1 en vez de nada.
                let new = wglGetProcAddress(name.as_ptr().cast()).map_or(0, |f| f as isize);
                if !(-1..=3).contains(&new) { new as _ } else { GetProcAddress(library, name.as_ptr().cast()).map_or(null(), |f| f as *const _) }
            };
            let gfx = Gfx::new(glow::Context::from_loader_function(load).into())?;
            Ok((gl, gfx))
        }
    }
}

/// Dibuja sin abrir ventanas.
pub fn oculto<T>(draw: impl FnOnce(&mut Gfx) -> Result<T, String>) -> Res<T> {
    let (_gl, mut gfx) = Gl::new()?;
    Ok(draw(&mut gfx)?)
}

/// Monitores conectados: nombre (DISPLAY1) y su lugar en el escritorio.
pub fn monitores() -> Vec<(String, RECT)> {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> i32 {
        // SAFETY: `all` es el vector de abajo, vivo durante la llamada.
        unsafe {
            let mut info: MONITORINFOEXW = zeroed();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, (&raw mut info).cast()) != 0 {
                let name = String::from_utf16_lossy(&info.szDevice);
                let name = name.trim_end_matches('\0').trim_start_matches(r"\\.\").to_string();
                (*(all as *mut Vec<(String, RECT)>)).push((name, info.monitorInfo.rcMonitor));
            }
        }
        1
    }
    let mut all: Vec<(String, RECT)> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(one), (&raw mut all) as LPARAM) };
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

fn clase(w: HWND) -> String {
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(w, name.as_mut_ptr(), 64) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

fn es_escritorio(w: HWND) -> bool {
    ["Progman", "WorkerW"].contains(&clase(w).as_str())
}

/// Ventanas a la vista, sin el escritorio, los paneles ni las capas invisibles que ponen algunos programas.
fn ventanas() -> Vec<RECT> {
    unsafe extern "system" fn one(w: HWND, all: LPARAM) -> i32 {
        // SAFETY: `all` es el vector de abajo, vivo durante la llamada.
        unsafe {
            let extra = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
            if IsWindowVisible(w) == 0 || IsIconic(w) != 0 || extra & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) != 0 || es_escritorio(w) {
                return 1;
            }
            // Las de otro escritorio virtual y las apps suspendidas dicen que son visibles, pero están ocultas.
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
            let mut r = RECT::default();
            if cloaked == 0 && GetWindowRect(w, &mut r) != 0 {
                (*(all as *mut Vec<RECT>)).push(r);
            }
        }
        1
    }
    let mut all: Vec<RECT> = Vec::new();
    unsafe { EnumWindows(Some(one), (&raw mut all) as LPARAM) };
    all
}

fn tapa(w: &RECT, screen: &RECT) -> bool {
    let wide = (w.right.min(screen.right) - w.left.max(screen.left)).max(0) as f32;
    let tall = (w.bottom.min(screen.bottom) - w.top.max(screen.top)).max(0) as f32;
    wide * tall >= (screen.right - screen.left) as f32 * (screen.bottom - screen.top) as f32 * ENOUGH
}

/// Dónde poner el fondo: la ventana que lo contiene y, si hace falta, la de los iconos, que debe quedar delante.
fn escritorio() -> Res<(HWND, HWND)> {
    unsafe extern "system" fn one(w: HWND, out: LPARAM) -> i32 {
        // SAFETY: `out` es la variable de abajo, viva durante la llamada.
        unsafe {
            if FindWindowExW(w, null_mut(), ancho("SHELLDLL_DefView").as_ptr(), null()).is_null() {
                return 1;
            }
            *(out as *mut HWND) = FindWindowExW(null_mut(), w, ancho("WorkerW").as_ptr(), null());
        }
        0
    }
    // SAFETY: solo se buscan ventanas; los textos viven durante las llamadas.
    unsafe {
        let progman = FindWindowW(ancho("Progman").as_ptr(), null());
        if progman.is_null() {
            return Err("no encuentro el escritorio de Windows".into());
        }
        // Le pide al escritorio que separe los iconos del fondo, como cuando cambia de imagen con un fundido.
        SendMessageTimeoutW(progman, 0x052C, 0xD, 1, SMTO_NORMAL, 1000, null_mut());
        let find = |class| FindWindowExW(progman, null_mut(), ancho(class).as_ptr(), null());
        let (icons, worker) = (find("SHELLDLL_DefView"), find("WorkerW"));
        // Desde Windows 11 24H2 las dos partes viven dentro de Progman.
        if !icons.is_null() && !worker.is_null() {
            return Ok((progman, icons));
        }
        let mut behind: HWND = null_mut();
        EnumWindows(Some(one), (&raw mut behind) as LPARAM);
        Ok((if behind.is_null() { progman } else { behind }, icons))
    }
}

struct Screen {
    name: String,
    area: RECT,
    window: HWND,
    dc: HDC,
    /// Tapado por ventanas; igual se dibuja una vez para que haya algo que mostrar.
    covered: bool,
    drawn: bool,
}

impl Screen {
    fn new(name: String, area: RECT) -> Res<Self> {
        let (host, icons) = escritorio()?;
        let window = crear(WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED)?;
        // SAFETY: ventanas recién obtenidas; si alguna ya no existe, Windows responde con un error.
        unsafe {
            SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA);
            SetWindowLongPtrW(window, GWL_STYLE, WS_CHILD as isize);
            SetParent(window, host);
            // Dentro de otra ventana, el lugar se cuenta desde la esquina de esa.
            let mut at = POINT { x: area.left, y: area.top };
            ScreenToClient(host, &mut at);
            let front = if icons.is_null() { HWND_TOP } else { icons };
            SetWindowPos(window, front, at.x, at.y, area.right - area.left, area.bottom - area.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let dc = GetDC(window);
            formato(dc)?;
            Ok(Screen { name, area, window, dc, covered: false, drawn: false })
        }
    }

    fn size(&self) -> [f32; 2] {
        [(self.area.right - self.area.left) as f32, (self.area.bottom - self.area.top) as f32]
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.window) };
    }
}

fn tecla(key: u16) {
    unsafe {
        keybd_event(key as u8, 0, 0, 0);
        keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

struct App {
    config: Config,
    scene: Scene,
    tex: Vec<glow::Texture>,
    screens: Vec<Screen>,
    audio: Option<Listener>,
    guard: Guard,
    /// Detenido en todos los monitores, por un juego o por la carga.
    paused: bool,
    /// Hasta cuándo sigue despierto por un clic, aunque el equipo esté ocupado.
    awake: Instant,
    pressed: bool,
    gfx: Gfx,
    // Al final: lo demás se suelta con el contexto todavía vivo.
    gl: Gl,
}

pub fn run(config: Config) -> Res<()> {
    let turno = Turno::tomar()?;
    limitar(MEMORIA, Some(50)).unwrap_or_else(|e| eprintln!("vitral: {e}"));
    // Sin esto, Windows agranda el dibujo en pantallas con escala y se ve borroso.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    // Antes de cargar nada: un cambio hecho mientras arranca no se debe perder.
    let started = stamp(&config_file());
    let mut scene = Scene::load(&fondo_dir(&config.fondo)?)?;
    let (gl, mut gfx) = Gl::new()?;
    let tex = gfx.load(&mut scene)?;
    println!("vitral: fondo «{}»", scene.name);
    let now = Instant::now();
    let mut app = App { config, scene, tex, screens: Vec::new(), audio: None, guard: Guard::default(), paused: false, awake: now, pressed: false, gfx, gl };
    app.monitors();

    let watched = |app: &App| [stamp(&config_file()), fondo_dir(&app.config.fondo).ok().and_then(|d| app.scene.edited(&d))];
    let mut before = watched(&app);
    before[0] = started;
    let (mut meter, mut last, mut second, mut measure) = (Meter::new(), now, now, now);
    let mut load = (None, None);
    loop {
        let every = Duration::from_secs(1) / if app.idle() { 5 } else { app.config.fps };
        let left = (last + every).saturating_duration_since(Instant::now());
        if turno.esperar(left.as_millis() as u32) {
            return Ok(());
        }
        // SAFETY: atiende los avisos de Windows para nuestras ventanas.
        unsafe {
            let mut msg: MSG = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
        if second.elapsed() >= Duration::from_secs(1) {
            second = Instant::now();
            let now = watched(&app);
            let fondo = app.config.fondo.clone();
            if now != before {
                if let Err(e) = app.reload(now[1] != before[1]) {
                    eprintln!("vitral: sigo como estaba: {e}");
                }
            }
            before = now;
            if app.config.fondo != fondo {
                before[1] = watched(&app)[1];
            }
            app.monitors();
            if measure.elapsed() >= Duration::from_secs(2) {
                measure = Instant::now();
                load = meter.sample();
                app.guard.step(load.0, load.1, &app.config);
            }
            app.covered();
            let pausa = match app.guard.reason {
                _ if !app.paused => None,
                Some(Reason::Cpu) => Some("cpu".into()),
                Some(Reason::Gpu) => Some("gpu".into()),
                None => Some("juego".into()),
            };
            let round = |v: Option<f32>| v.map(|v| v.round() as u32);
            Aviso { cpu: round(load.0), gpu: round(load.1), pausa, pid: std::process::id() }.save();
        }
        app.mouse();
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        if !app.idle() {
            app.tick(dt)?;
        }
    }
}

impl App {
    /// No hay ningún monitor que necesite un cuadro nuevo.
    fn idle(&self) -> bool {
        self.screens.iter().all(|s| s.covered && s.drawn)
    }

    /// Abre lo que falte y cierra lo que sobre: cambia un monitor, un ajuste, o se reinicia el escritorio.
    fn monitors(&mut self) {
        let want: Vec<_> = monitores().into_iter().filter(|(n, _)| !self.config.monitores_apagados.contains(n)).collect();
        let edges = |r: &RECT| [r.left, r.top, r.right, r.bottom];
        self.screens.retain(|s| unsafe { IsWindow(s.window) } != 0 && want.iter().any(|(n, r)| *n == s.name && edges(r) == edges(&s.area)));
        for (name, area) in want {
            if self.screens.iter().all(|s| s.name != name) {
                match Screen::new(name, area) {
                    Ok(s) => self.screens.push(s),
                    Err(e) => return eprintln!("vitral: {e}"),
                }
            }
        }
    }

    /// Aplica los ajustes nuevos sin cerrar nada. Si algo está mal, todo sigue como estaba.
    fn reload(&mut self, scene_edited: bool) -> Res<()> {
        let new = Config::load()?;
        if scene_edited || new.fondo != self.config.fondo {
            let mut scene = Scene::load(&fondo_dir(&new.fondo)?)?;
            let tex = self.gfx.load(&mut scene)?;
            std::mem::replace(&mut self.tex, tex).into_iter().for_each(|t| self.gfx.delete(t));
            println!("vitral: fondo «{}»", scene.name);
            self.scene = scene;
        }
        self.config = new;
        if !self.config.pausar_con_carga {
            self.guard = Guard::default();
        }
        // Que un monitor tapado también muestre el cambio.
        self.screens.iter_mut().for_each(|s| s.drawn = false);
        Ok(())
    }

    /// Deja quietos los monitores tapados y despierta los que se destaparon.
    fn covered(&mut self) {
        let mut state = 0;
        unsafe { SHQueryUserNotificationState(&mut state) };
        let game = self.config.pausar_en_juegos && [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&state);
        self.paused = game || (self.guard.reason.is_some() && Instant::now() >= self.awake);
        // Detenido tampoco escucha la música.
        let listen = self.config.musica && !self.paused;
        if listen != self.audio.is_some() {
            self.audio = listen.then(Listener::start);
        }
        let windows = ventanas();
        for s in &mut self.screens {
            s.covered = self.paused || windows.iter().any(|w| tapa(w, &s.area));
        }
    }

    /// Detrás de los iconos no llegan los avisos del ratón: se mira dónde está, y si ahí se ve el escritorio.
    // shortcut: un clic en un icono también le llega al fondo; preguntarle a la lista de iconos si a alguien le molesta.
    fn mouse(&mut self) {
        let mut at = POINT::default();
        let (down, under) = unsafe {
            GetCursorPos(&mut at);
            // El bit bajo avisa de un clic que empezó y terminó entre dos miradas.
            let key = GetAsyncKeyState(VK_LBUTTON as i32) as u16;
            (key & 0x8001 != 0, es_escritorio(GetAncestor(WindowFromPoint(at), GA_ROOT)))
        };
        let click = down && !self.pressed;
        self.pressed = down;
        let inside = |s: &&Screen| at.x >= s.area.left && at.x < s.area.right && at.y >= s.area.top && at.y < s.area.bottom;
        let Some(s) = self.screens.iter().find(inside).filter(|_| under && self.config.clics) else { return self.scene.pointer(None) };
        let [w, h] = s.size();
        let p = View::cover(self.scene.size, w, h).to_scene((at.x - s.area.left) as f32, (at.y - s.area.top) as f32);
        self.scene.pointer(Some(p));
        if !click || !self.scene.hits().any(|[x, y, w, h]| p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h) {
            return;
        }
        self.awake = Instant::now() + AWAKE;
        self.covered();
        match self.scene.click(p) {
            Some(Action::PausarMusica) => tecla(VK_MEDIA_PLAY_PAUSE),
            Some(Action::SiguienteCancion) => tecla(VK_MEDIA_NEXT_TRACK),
            None => {}
        }
    }

    fn tick(&mut self, dt: f32) -> Res<()> {
        let audio = self.audio.as_ref().map(Listener::get).unwrap_or_default();
        self.scene.update(dt, &audio);
        // Aunque se haya cerrado la ventana de un monitor, el contexto sigue en la invisible.
        unsafe { wglMakeCurrent(GetDC(self.gl.window), self.gl.context) };
        self.gfx.refresh(&mut self.scene, &mut self.tex)?;
        let mut quads = Vec::new();
        self.scene.draw(&audio, &mut quads);
        // Con alfa premultiplicado basta oscurecer el color.
        for q in &mut quads {
            q.color[..3].iter_mut().for_each(|c| *c *= self.config.brillo);
        }
        for s in self.screens.iter_mut().filter(|s| !(s.covered && s.drawn)) {
            // Falla si el escritorio se reinició: `monitors` la vuelve a abrir.
            if unsafe { wglMakeCurrent(s.dc, self.gl.context) } == 0 {
                continue;
            }
            let [w, h] = s.size();
            self.gfx.begin(w as i32, h as i32);
            self.gfx.draw(View::cover(self.scene.size, w, h), w, h, &self.tex, &quads, Some((&self.scene, &audio)));
            unsafe { SwapBuffers(s.dc) };
            s.drawn = true;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_cuenta_lo_que_de_verdad_tapa() {
        let rect = |left, top, right, bottom| RECT { left, top, right, bottom };
        let (left, right) = (rect(0, 0, 1920, 1080), rect(1920, 0, 3840, 1080));
        assert!(tapa(&rect(-8, -8, 1928, 1040), &left));
        assert!(!tapa(&rect(-8, -8, 1928, 1040), &right));
        assert!(!tapa(&rect(0, 0, 960, 1040), &left));
    }
}
