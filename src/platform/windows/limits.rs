//! Limits Windows enforces on this program, like `vitral.service`. No safe library offers the one of the processor.
use std::{ffi::c_void, ptr::null};
use windows_sys::Win32::{
    Foundation::HANDLE,
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE, JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
            JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectCpuRateControlInformation, JobObjectExtendedLimitInformation, SetInformationJobObject,
        },
        Threading::GetCurrentProcess,
    },
};

/// Memory, and processor in hundredths of a core.
pub fn limit(memory: u64, cpu: Option<u32>) -> Result<(), String> {
    let set = |job: HANDLE, class, info: *const c_void, size: usize| unsafe { SetInformationJobObject(job, class, info, size as u32) != 0 };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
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
