use crate::{Result, Value};
use std::{
    io,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::{ChildExt, CommandExt},
    },
    process::{Child, Command},
    ptr::null,
};
use windows_sys::Win32::System::{
    JobObjects::*,
    Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, ResumeThread},
};

pub fn valid(cpu: u64, mem: u64) -> bool {
    cpu <= 100 && (mem == 0 || (128..=1048576).contains(&mem))
}

pub fn label(v: &Value) -> Option<String> {
    let mut parts = vec![];
    if v["cpuPercent"] != 0 {
        parts.push(format!("CPU {}%", v["cpuPercent"]));
    }
    if v["memoryMiB"] != 0 {
        parts.push(format!("Memory {} MiB", v["memoryMiB"]));
    }
    (!parts.is_empty()).then(|| parts.join("    ·    "))
}

fn job(v: &Value) -> Result<OwnedHandle> {
    let cpu = v["cpuPercent"].as_u64().ok_or("CPU limit")?;
    let mem = v["memoryMiB"].as_u64().ok_or("Memory limit")?;
    if !valid(cpu, mem) {
        return Err("Invalid limits".into());
    }
    unsafe {
        let handle = CreateJobObjectW(null(), null());
        if handle.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let job = OwnedHandle::from_raw_handle(handle);
        if mem > 0 {
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_JOB_MEMORY;
            info.JobMemoryLimit = usize::try_from(mem * 1024 * 1024)?;
            if SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size_of_val(&info) as u32,
            ) == 0
            {
                return Err(io::Error::last_os_error().into());
            }
        }
        if cpu > 0 {
            let info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
                ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE
                    | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
                Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 {
                    CpuRate: cpu as u32 * 100,
                },
            };
            if SetInformationJobObject(
                handle,
                JobObjectCpuRateControlInformation,
                (&raw const info).cast(),
                size_of_val(&info) as u32,
            ) == 0
            {
                return Err(io::Error::last_os_error().into());
            }
        }
        Ok(job)
    }
}

pub fn spawn(cmd: &mut Command, v: &Value) -> Result<Child> {
    if v["cpuPercent"] == 0 && v["memoryMiB"] == 0 {
        return Ok(cmd.creation_flags(CREATE_NO_WINDOW).spawn()?);
    }
    let job = job(v)?;
    // Assign before any application code can start descendants. The job survives
    // while it has members, including after the monitor exits.
    let mut child = cmd
        .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
        .spawn()?;
    unsafe {
        if AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) == 0
            || ResumeThread(child.main_thread_handle().as_raw_handle()) == u32::MAX
        {
            let err = io::Error::last_os_error();
            child.kill()?;
            child.wait()?;
            return Err(format!("Task could not start with the requested limits: {err}").into());
        }
    }
    Ok(child)
}

#[test]
fn windows_cpu_rate() {
    let job = job(&serde_json::json!({"cpuPercent":25,"memoryMiB":0})).unwrap();
    let mut info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION::default();
    unsafe {
        assert_ne!(
            QueryInformationJobObject(
                job.as_raw_handle(),
                JobObjectCpuRateControlInformation,
                (&raw mut info).cast(),
                size_of_val(&info) as u32,
                std::ptr::null_mut()
            ),
            0
        );
        assert_eq!(info.Anonymous.CpuRate, 2500);
        assert_ne!(info.ControlFlags & JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, 0);
    }
}
