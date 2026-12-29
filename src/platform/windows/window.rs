//! The wallpaper on Windows: one window per monitor behind the desktop icons, with OpenGL 3.3.
use crate::{
    audio::Attention,
    load::{Fullscreen, Guard, Meter, Reason},
    config::{Status, Config, config_file},
    gfx::Gfx,
    scene::{Action, stamp},
    stage::Stage,
};
use super::{Res, limits::limit, tray};
use crate::{platform::Order, turn::Turn};
use std::{
    ffi::{CString, c_void},
    mem::{size_of, transmute, zeroed},
    os::windows::process::CommandExt,
    process::Command,
    ptr::{null, null_mut},
    thread,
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
    System::{LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW}, Threading::CREATE_BREAKAWAY_FROM_JOB},
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
        Input::KeyboardAndMouse::{GetAsyncKeyState, KEYEVENTF_KEYUP, VK_LBUTTON, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, keybd_event},
        Shell::{QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
        WindowsAndMessaging::*,
    },
};


/// Enough to see the longest reaction to a click in full.
const AWAKE: Duration = Duration::from_secs(30);
/// A maximized window leaves only the taskbar visible.
const ENOUGH: f32 = 0.9;
/// The video driver counts part of its memory here: that is why it is more than on Linux.
const MEMORY: u64 = 1 << 30;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn receive(w: HWND, msg: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            // It is drawn at the engine's pace, not when Windows asks.
            WM_PAINT => {
                ValidateRect(w, null());
                0
            }
            WM_ERASEBKGND => 1,
            // It never takes the mouse from the desktop.
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            _ => DefWindowProcW(w, msg, a, b),
        }
    }
}

fn create_window(style: WINDOW_STYLE, extra: WINDOW_EX_STYLE) -> Res<HWND> {
    let name = wide("VitralWallpaper");
    // SAFETY: the texts live during the calls.
    let w = unsafe {
        let module = GetModuleHandleW(null());
        // Registering it again fails harmlessly.
        RegisterClassW(&WNDCLASSW { style: CS_OWNDC, lpfnWndProc: Some(receive), hInstance: module, lpszClassName: name.as_ptr(), ..zeroed() });
        CreateWindowExW(extra, name.as_ptr(), name.as_ptr(), style, 0, 0, 16, 16, null_mut(), null_mut(), module, null())
    };
    if w.is_null() { Err(tr!("Windows did not allow creating the wallpaper window").into()) } else { Ok(w) }
}

/// Every window uses the same format, to share a single context.
fn set_format(dc: HDC) -> Res<()> {
    let want = PIXELFORMATDESCRIPTOR {
        nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16,
        nVersion: 1,
        dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
        cColorBits: 32,
        // SAFETY: they are numbers; zero means "don't care".
        ..unsafe { zeroed() }
    };
    let ok = unsafe { SetPixelFormat(dc, ChoosePixelFormat(dc, &want), &want) } != 0;
    if ok { Ok(()) } else { Err(tr!("the graphics card does not offer OpenGL").into()) }
}

/// An OpenGL context with its own invisible window: it survives even if the monitors' windows close.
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
        let window = create_window(WS_POPUP, 0)?;
        // SAFETY: signatures from wglext.h; the pointers are checked before use.
        unsafe {
            let dc = GetDC(window);
            set_format(dc)?;
            // Any context is needed to ask for a modern one.
            let first = wglCreateContext(dc);
            wglMakeCurrent(dc, first);
            type Create = unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC;
            let create = wglGetProcAddress(c"wglCreateContextAttribsARB".as_ptr().cast());
            // Version 3.3 (0x2091 and 0x2092), core profile (0x9126).
            let want = [0x2091, 3, 0x2092, 3, 0x9126, 1, 0];
            let context = create.map_or(null_mut(), |f| transmute::<_, Create>(f)(dc, null_mut(), want.as_ptr()));
            wglMakeCurrent(null_mut(), null_mut());
            wglDeleteContext(first);
            let gl = Gl { window, context };
            if context.is_null() || wglMakeCurrent(dc, context) == 0 {
                return Err(tr!("the graphics card does not offer OpenGL 3.3; try updating its driver").into());
            }
            // The engine sets the pace, so SwapBuffers never blocks.
            if let Some(f) = wglGetProcAddress(c"wglSwapIntervalEXT".as_ptr().cast()) {
                transmute::<_, unsafe extern "system" fn(i32) -> i32>(f)(0);
            }
            let library = LoadLibraryW(wide("opengl32.dll").as_ptr());
            let load = |name: &str| -> *const c_void {
                let name = CString::new(name).unwrap_or_default();
                // Old functions are only in the library, and some drivers answer 1, 2, 3 or -1 instead of nothing.
                let new = wglGetProcAddress(name.as_ptr().cast()).map_or(0, |f| f as isize);
                if !(-1..=3).contains(&new) { new as _ } else { GetProcAddress(library, name.as_ptr().cast()).map_or(null(), |f| f as *const _) }
            };
            let gfx = Gfx::new(glow::Context::from_loader_function(load).into())?;
            Ok((gl, gfx))
        }
    }
}

/// Draws without opening windows.
pub fn offscreen<T>(draw: impl FnOnce(&mut Gfx) -> Result<T, String>) -> Res<T> {
    let (_gl, mut gfx) = Gl::new()?;
    Ok(draw(&mut gfx)?)
}

/// Connected monitors: name (DISPLAY1) and place on the desktop.
pub fn monitors() -> Vec<(String, RECT)> {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> i32 {
        // SAFETY: `all` is the vector below, alive during the call.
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

fn kind(w: HWND) -> String {
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(w, name.as_mut_ptr(), 64) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

fn is_desktop(w: HWND) -> bool {
    ["Progman", "WorkerW"].contains(&kind(w).as_str())
}

fn fullscreen() -> Fullscreen {
    let mut state = 0;
    unsafe { SHQueryUserNotificationState(&mut state) };
    match state {
        QUNS_RUNNING_D3D_FULL_SCREEN => Fullscreen::Game,
        QUNS_BUSY | QUNS_PRESENTATION_MODE => Fullscreen::Something,
        _ => Fullscreen::Nothing,
    }
}

/// Windows in view, without the desktop, the panels or the invisible layers some programs add.
fn open_windows() -> Vec<RECT> {
    unsafe extern "system" fn one(w: HWND, all: LPARAM) -> i32 {
        // SAFETY: `all` is the vector below, alive during the call.
        unsafe {
            let extra = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
            if IsWindowVisible(w) == 0 || IsIconic(w) != 0 || extra & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) != 0 || is_desktop(w) {
                return 1;
            }
            // Those on another virtual desktop and suspended apps claim to be visible, but are hidden.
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

fn covers(w: &RECT, screen: &RECT) -> bool {
    let wide = (w.right.min(screen.right) - w.left.max(screen.left)).max(0) as f32;
    let tall = (w.bottom.min(screen.bottom) - w.top.max(screen.top)).max(0) as f32;
    wide * tall >= (screen.right - screen.left) as f32 * (screen.bottom - screen.top) as f32 * ENOUGH
}

/// Where to put the wallpaper: the window that holds it and, if needed, the icons' one, which must stay in front.
fn desktop() -> Res<(HWND, HWND)> {
    unsafe extern "system" fn one(w: HWND, out: LPARAM) -> i32 {
        // SAFETY: `out` is the variable below, alive during the call.
        unsafe {
            if FindWindowExW(w, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null()).is_null() {
                return 1;
            }
            *(out as *mut HWND) = FindWindowExW(null_mut(), w, wide("WorkerW").as_ptr(), null());
        }
        0
    }
    // SAFETY: it only looks for windows; the texts live during the calls.
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null());
        if progman.is_null() {
            return Err(tr!("the Windows desktop could not be found").into());
        }
        // Asks the desktop to separate the icons from the background, as when it fades between images.
        SendMessageTimeoutW(progman, 0x052C, 0xD, 1, SMTO_NORMAL, 1000, null_mut());
        let find = |class| FindWindowExW(progman, null_mut(), wide(class).as_ptr(), null());
        let (icons, worker) = (find("SHELLDLL_DefView"), find("WorkerW"));
        // Since Windows 11 24H2 both parts live inside Progman.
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
    /// Covered by windows; it is still drawn once so there is something to show.
    covered: bool,
    /// The version of the wallpaper it shows.
    drawn: Option<u64>,
}

impl Screen {
    fn new(name: String, area: RECT) -> Res<Self> {
        let (host, icons) = desktop()?;
        let window = create_window(WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED)?;
        // SAFETY: freshly obtained windows; if one no longer exists, Windows answers with an error.
        unsafe {
            SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA);
            SetWindowLongPtrW(window, GWL_STYLE, WS_CHILD as isize);
            SetParent(window, host);
            // Inside another window, the place is counted from that one's corner.
            let mut at = POINT { x: area.left, y: area.top };
            ScreenToClient(host, &mut at);
            let front = if icons.is_null() { HWND_TOP } else { icons };
            SetWindowPos(window, front, at.x, at.y, area.right - area.left, area.bottom - area.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let dc = GetDC(window);
            set_format(dc)?;
            Ok(Screen { name, area, window, dc, covered: false, drawn: None })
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

fn press_key(key: u16) {
    unsafe {
        keybd_event(key as u8, 0, 0, 0);
        keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Brings the panel to the front, or opens it.
fn open_panel() {
    // SAFETY: the texts live during the call; if the window closes meanwhile, Windows answers with an error.
    let open = unsafe {
        // The first name is the one winit gives to its windows.
        let w = FindWindowW(wide("Window Class").as_ptr(), wide("Vitral").as_ptr());
        if IsIconic(w) != 0 {
            ShowWindow(w, SW_RESTORE);
        }
        SetForegroundWindow(w);
        !w.is_null()
    };
    if !open {
        // Without the limits of the wallpaper.
        let panel = Command::new(crate::panel()).creation_flags(CREATE_BREAKAWAY_FROM_JOB).spawn();
        panel.map(drop).unwrap_or_else(|e| eprintln!("vitral: {e}"));
    }
}

struct App {
    config: Config,
    stage: Stage,
    screens: Vec<Screen>,
    audio: Attention,
    guard: Guard,
    /// Paused on every monitor, because of a game or the load.
    paused: bool,
    /// Until when it stays awake after a click, even if the computer is busy.
    awake: Instant,
    pressed: bool,
    tray: Option<tray_icon::TrayIcon>,
    /// When the panel was last asked for.
    opened: Option<Instant>,
    gfx: Gfx,
    // Last: everything else is dropped with the context still alive.
    gl: Gl,
}

pub fn run(config: Config) -> Res<()> {
    let turn = Turn::take()?;
    limit(MEMORY, Some(50)).unwrap_or_else(|e| eprintln!("vitral: {e}"));
    // Without this, Windows enlarges the drawing on scaled screens and it looks blurry.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    // Before loading anything: a change made while starting must not be lost.
    let started = stamp(&config_file());
    let (gl, gfx) = Gl::new()?;
    let now = Instant::now();
    let mut app = App { config, stage: Stage::default(), screens: Vec::new(), audio: Attention::default(), guard: Guard::default(), paused: false, awake: now, pressed: false, tray: None, opened: None, gfx, gl };
    app.show_tray();
    app.monitors();
    app.sync(true)?;

    let mut before = started;
    let (mut meter, mut last, mut second, mut measure) = (Meter::new(), now, now, now);
    let mut load = (None, None);
    loop {
        let every = Duration::from_secs(1) / if app.idle() { 5 } else { app.config.fps };
        let left = (last + every).saturating_duration_since(Instant::now());
        thread::sleep(left);
        // SAFETY: handles Windows messages for our windows.
        unsafe {
            let mut msg: MSG = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
        for order in tray::orders() {
            match order {
                Order::Quit => return Ok(()),
                // The second half of a double click comes before the window does.
                Order::Open if app.opened.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) => {
                    app.opened = Some(Instant::now());
                    open_panel();
                }
                Order::Open => {}
            }
        }
        if second.elapsed() >= Duration::from_secs(1) {
            second = Instant::now();
            if turn.asked_to_stop() {
                return Ok(());
            }
            let now = stamp(&config_file());
            if now != before {
                if let Err(e) = app.reload() {
                    eprintln!("vitral: staying as it was: {e}");
                }
            }
            before = now;
            app.monitors();
            app.sync(false)?;
            if measure.elapsed() >= Duration::from_secs(2) {
                measure = Instant::now();
                load = meter.sample();
                app.guard.step(load.0, load.1, fullscreen(), &app.config);
            }
            app.covered();
            let pause = app.guard.reason().filter(|_| app.paused).map(|r| match r {
                Reason::Cpu => "cpu".into(),
                Reason::Gpu => "gpu".into(),
                Reason::Game => "game".into(),
            });
            let round = |v: Option<f32>| v.map(|v| v.round() as u32);
            Status { cpu: round(load.0), gpu: round(load.1), pause, pid: std::process::id() }.save();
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
    /// No monitor needs a new frame.
    fn idle(&self) -> bool {
        self.screens.iter().all(|s| s.covered && s.drawn.is_some())
    }

    /// Opens what is missing and closes what is extra: a monitor or a setting changed, or the desktop restarted.
    fn monitors(&mut self) {
        let want: Vec<_> = monitors().into_iter().filter(|(n, _)| !self.config.disabled_monitors.contains(n)).collect();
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

    /// Applies the new settings without closing anything. If something is wrong, everything stays as it was.
    fn reload(&mut self) -> Res<()> {
        let new = Config::load()?;
        crate::i18n::set(&new.language);
        let old = std::mem::replace(&mut self.config, new);
        if (self.config.tray, &self.config.language) != (old.tray, &old.language) {
            self.show_tray();
        }
        self.sync(true)
    }

    fn show_tray(&mut self) {
        // First the old one goes away.
        self.tray = None;
        self.tray = self.config.tray.then(tray::show).flatten();
    }

    /// Puts on every monitor what it has to show now.
    fn sync(&mut self, redraw: bool) -> Res<()> {
        // Uploading images needs the context, and drawing left it in some monitor's window.
        unsafe { wglMakeCurrent(GetDC(self.gl.window), self.gl.context) };
        let names: Vec<_> = self.screens.iter().map(|s| s.name.clone()).collect();
        if self.stage.sync(&mut self.gfx, &self.config, &names)? || redraw {
            // So a covered monitor also shows the change.
            self.screens.iter_mut().for_each(|s| s.drawn = None);
        }
        Ok(())
    }

    /// Stills covered monitors and wakes the uncovered ones.
    fn covered(&mut self) {
        let reason = self.guard.reason();
        self.paused = reason == Some(Reason::Game) || (reason.is_some() && Instant::now() >= self.awake);
        let windows = open_windows();
        for s in &mut self.screens {
            s.covered = self.paused || windows.iter().any(|w| covers(w, &s.area));
        }
        self.audio.update(self.config.music, self.screens.iter().any(|s| !s.covered));
    }

    /// Mouse messages do not arrive behind the icons: look at where it is, and whether the desktop is visible there.
    // shortcut: a click on an icon also reaches the wallpaper; ask the icon list if it bothers anyone.
    fn mouse(&mut self) {
        let mut at = POINT::default();
        let (down, under) = unsafe {
            GetCursorPos(&mut at);
            // The low bit reports a click that started and ended between two looks.
            let key = GetAsyncKeyState(VK_LBUTTON as i32) as u16;
            (key & 0x8001 != 0, is_desktop(GetAncestor(WindowFromPoint(at), GA_ROOT)))
        };
        let click = down && !self.pressed;
        self.pressed = down;
        let inside = |s: &&Screen| at.x >= s.area.left && at.x < s.area.right && at.y >= s.area.top && at.y < s.area.bottom;
        let Some(s) = self.screens.iter().find(inside).filter(|_| under && self.config.clicks) else { return self.stage.pointer(None) };
        let (size, name) = (s.size(), s.name.clone());
        let Some(show) = self.stage.on(&name) else { return };
        let p = show.view(size).to_scene((at.x - s.area.left) as f32, (at.y - s.area.top) as f32);
        let hit = show.scene.hits().any(|[x, y, w, h]| p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h);
        self.stage.pointer(Some((&name, p)));
        if !click || !hit {
            return;
        }
        self.awake = Instant::now() + AWAKE;
        self.covered();
        match self.stage.on_mut(&name).and_then(|s| s.scene.click(p)) {
            Some(Action::PauseMusic) => press_key(VK_MEDIA_PLAY_PAUSE),
            Some(Action::NextTrack) => press_key(VK_MEDIA_NEXT_TRACK),
            None => {}
        }
    }

    fn tick(&mut self, dt: f32) -> Res<()> {
        let audio = self.audio.get();
        // Even if a monitor's window closed, the context lives on in the invisible one.
        unsafe { wglMakeCurrent(GetDC(self.gl.window), self.gl.context) };
        let drawn = |m: &str| self.screens.iter().any(|s| s.name == m && !(s.covered && s.drawn.is_some()));
        self.stage.step(&self.gfx, drawn, dt, &audio, self.config.brightness)?;
        for s in self.screens.iter_mut().filter(|s| !(s.covered && s.drawn.is_some())) {
            let Some(show) = self.stage.on(&s.name) else { continue };
            // A photo does not move: the card does not have to draw it again.
            if s.drawn == Some(show.version) {
                continue;
            }
            // Fails if the desktop restarted: `monitors` opens it again.
            if unsafe { wglMakeCurrent(s.dc, self.gl.context) } == 0 {
                continue;
            }
            show.paint(&mut self.gfx, s.size(), self.config.detail, &audio)?;
            unsafe { SwapBuffers(s.dc) };
            s.drawn = Some(show.version);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_counts_what_really_covers() {
        let rect = |left, top, right, bottom| RECT { left, top, right, bottom };
        let (left, right) = (rect(0, 0, 1920, 1080), rect(1920, 0, 3840, 1080));
        assert!(covers(&rect(-8, -8, 1928, 1040), &left));
        assert!(!covers(&rect(-8, -8, 1928, 1040), &right));
        assert!(!covers(&rect(0, 0, 960, 1040), &left));
    }
}
