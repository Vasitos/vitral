//! What is asked of Windows that is not drawing.
use std::{ffi::c_void, ptr::null};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, FILETIME, GetLastError, HANDLE, SYSTEMTIME, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Globalization::{GetDateFormatEx, GetTimeFormatEx, GetUserDefaultLocaleName, GetUserDefaultUILanguage, LCIDToLocaleName},
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE, JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
            JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectCpuRateControlInformation, JobObjectExtendedLimitInformation, SetInformationJobObject,
        },
        SystemInformation::GetLocalTime,
        Threading::{
            CreateEventW, EVENT_MODIFY_STATE, GetCurrentProcess, GetSystemTimes, OpenEventW, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent,
            WaitForSingleObject,
        },
    },
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn number(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

/// Total and idle time of all cores.
pub fn cpu_times() -> Option<(u64, u64)> {
    let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
    // SAFETY: all three point to our own memory.
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0;
    // Idle time is already counted inside `kernel`.
    ok.then(|| (number(kernel) + number(user), number(idle)))
}

/// Limits Windows enforces on this program, like `vitral.service`: memory, and processor in hundredths of a core.
pub fn limit(memory: u64, cpu: Option<u32>) -> Result<(), String> {
    let set = |job: HANDLE, class, info: *const c_void, size: usize| unsafe { SetInformationJobObject(job, class, info, size as u32) != 0 };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
    limits.ProcessMemoryLimit = memory as usize;
    // SAFETY: the data lives during the calls. The job stays open on purpose: it lasts as long as the program.
    let ok = unsafe {
        let job = CreateJobObjectW(null(), null());
        let mut ok = set(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits));
        if let Some(percent) = cpu {
            // Windows wants it over all cores together, in ten-thousandths.
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
            let mut rate = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION { ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, ..Default::default() };
            rate.Anonymous.CpuRate = (percent * 100 / cores).max(1);
            ok &= set(job, JobObjectCpuRateControlInformation, (&raw const rate).cast(), size_of_val(&rate));
        }
        ok && AssignProcessToJobObject(job, GetCurrentProcess()) != 0
    };
    if ok { Ok(()) } else { Err(tr!("Windows did not accept the resource limits").into()) }
}

/// Exists while the wallpaper is running, and setting it turns it off. That way the panel finds it without searching processes.
pub struct Turn(HANDLE);

/// In Spanish since 0.1.0: with another name, an old engine and a new one could run at once.
fn event_name() -> Vec<u16> {
    wide("Local\\VitralEncendido")
}

impl Turn {
    pub fn take() -> Result<Self, String> {
        // SAFETY: the name ends in zero.
        unsafe {
            let event = CreateEventW(null(), 1, 0, event_name().as_ptr());
            if event.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
                return Err(tr!("the wallpaper is already on").into());
            }
            Ok(Turn(event))
        }
    }

    /// Waits until it is time to go on. `true` if asked to stop.
    pub fn wait(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
    }

    /// Tells whether a wallpaper is running, and with `stop` asks it to quit.
    pub fn other(stop: bool) -> bool {
        // SAFETY: what is opened gets closed.
        unsafe {
            let event = OpenEventW(EVENT_MODIFY_STATE, 0, event_name().as_ptr());
            if event.is_null() {
                return false;
            }
            if stop {
                SetEvent(event);
            }
            CloseHandle(event);
            true
        }
    }
}

/// Whether the program with that number is still open.
pub fn alive(pid: u32) -> bool {
    // SAFETY: what is opened gets closed.
    unsafe {
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        !p.is_null() && {
            let alive = WaitForSingleObject(p, 0) == WAIT_TIMEOUT;
            CloseHandle(p);
            alive
        }
    }
}

/// The system's language, or the one it writes dates in: Windows lets people choose them apart.
pub fn language(dates: bool) -> String {
    let mut name = [0u16; 85];
    // SAFETY: the size is the buffer's.
    let n = unsafe {
        if dates { GetUserDefaultLocaleName(name.as_mut_ptr(), 85) } else { LCIDToLocaleName(GetUserDefaultUILanguage().into(), name.as_mut_ptr(), 85, 0) }
    };
    String::from_utf16_lossy(&name[..(n as usize).saturating_sub(1)])
}

/// The local time in a `strftime` format. Unknown codes are left as they are: the format may be someone else's.
pub fn date(format: &str) -> String {
    let mut now = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut now) };
    format_date(format, &now)
}

fn format_date(format: &str, at: &SYSTEMTIME) -> String {
    let ask = |picture: &str, time: bool| {
        let (picture, mut out) = (wide(picture), [0u16; 128]);
        // SAFETY: zero-terminated texts, and the size is the buffer's. Without a locale, it uses the person's.
        let n = unsafe {
            if time {
                GetTimeFormatEx(null(), 0, at, picture.as_ptr(), out.as_mut_ptr(), 128)
            } else {
                GetDateFormatEx(null(), 0, at, picture.as_ptr(), out.as_mut_ptr(), 128, null())
            }
        };
        String::from_utf16_lossy(&out[..(n as usize).saturating_sub(1)])
    };
    let mut out = String::new();
    let mut rest = format.chars();
    while let Some(c) = rest.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        // With `-` it goes without the leading zero.
        let (short, code) = match rest.next() {
            Some('-') => (true, rest.next()),
            c => (false, c),
        };
        let (long, brief, time) = match code {
            Some('A') => ("dddd", "dddd", false),
            Some('a') => ("ddd", "ddd", false),
            Some('B') => ("MMMM", "MMMM", false),
            Some('b') => ("MMM", "MMM", false),
            Some('d') => ("dd", "d", false),
            Some('m') => ("MM", "M", false),
            Some('Y') => ("yyyy", "yyyy", false),
            Some('y') => ("yy", "yy", false),
            Some('H') => ("HH", "H", true),
            Some('I') => ("hh", "h", true),
            Some('M') => ("mm", "m", true),
            Some('S') => ("ss", "s", true),
            Some('p') => ("tt", "tt", true),
            Some('%') => {
                out.push('%');
                continue;
            }
            other => {
                out.push('%');
                out.extend(short.then_some('-').into_iter().chain(other));
                continue;
            }
        };
        out += &ask(if short { brief } else { long }, time);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_with_linux_formats() {
        let at = SYSTEMTIME { wYear: 2026, wMonth: 12, wDayOfWeek: 5, wDay: 5, wHour: 9, wMinute: 7, wSecond: 3, wMilliseconds: 0 };
        assert_eq!(format_date("%H:%M:%S", &at), "09:07:03");
        assert_eq!(format_date("%-d/%m/%Y %-H 100%% %Q %", &at), "5/12/2026 9 100% %Q %");
        assert!(format_date("%A of %B", &at).len() > 8);
    }

    #[test]
    fn measures_the_processor() {
        let (total, idle) = cpu_times().unwrap();
        assert!(total > idle && idle > 0);
        assert!(alive(std::process::id()));
    }
}
