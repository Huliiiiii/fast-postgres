use std::io;
use std::time::{Duration, Instant};

#[cfg(unix)]
pub(super) fn client_cpu_time() -> (Duration, Duration) {
    let mut usage = std::mem::MaybeUninit::uninit();
    // SAFETY: getrusage writes to a valid rusage buffer and initializes it on success.
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } != 0 {
        panic!("getrusage failed: {}", io::Error::last_os_error());
    }
    // SAFETY: getrusage succeeded.
    let usage = unsafe { usage.assume_init() };
    let duration = |t: libc::timeval| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000);
    (duration(usage.ru_utime), duration(usage.ru_stime))
}

#[cfg(windows)]
pub(super) fn client_cpu_time() -> (Duration, Duration) {
    use winapi::shared::minwindef::FILETIME;
    use winapi::um::processthreadsapi::{GetCurrentProcess, GetProcessTimes};

    let [mut created, mut exited, mut system, mut user] = [FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    }; 4];
    // SAFETY: The current process handle is valid and each output has its own storage.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut system,
            &mut user,
        )
    };
    if ok == 0 {
        panic!("GetProcessTimes failed: {}", io::Error::last_os_error());
    }
    let duration = |t: FILETIME| {
        let ticks = (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        Duration::from_nanos(ticks * 100)
    };
    (duration(user), duration(system))
}

// Linux targets supported by perf-event-open-sys.
#[cfg(all(
    target_os = "linux",
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "powerpc64",
        target_arch = "loongarch64"
    )
))]
pub(super) mod instructions {
    use std::sync::Mutex;

    use perf_event::{Builder, Counter, events::Hardware};

    // Open before creating runtime and driver threads so they inherit the counter.
    static COUNTER: Mutex<Option<Counter>> = Mutex::new(None);

    pub(crate) fn prepare() {
        let mut builder = Builder::new().kind(Hardware::INSTRUCTIONS);
        builder.inherit(true).exclude_kernel(true).exclude_hv(true);
        *COUNTER.lock().unwrap() = builder.build().ok();
    }

    pub(crate) fn start() {
        let mut counter = COUNTER.lock().unwrap();
        if let Some(event) = counter.as_mut()
            && event.enable().is_err()
        {
            *counter = None;
        }
    }

    pub(crate) fn finish() -> Option<u64> {
        let mut counter = COUNTER.lock().unwrap().take()?;
        counter.disable().ok()?;
        let reading = counter.read_count_and_time().ok()?;
        (reading.time_running == reading.time_enabled
            && reading.time_running > 0
            && reading.count > 0)
            .then_some(reading.count)
    }
}

#[cfg(not(all(
    target_os = "linux",
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "powerpc64",
        target_arch = "loongarch64"
    )
)))]
pub(super) mod instructions {
    pub(crate) fn prepare() {}
    pub(crate) fn start() {}
    pub(crate) fn finish() -> Option<u64> {
        None
    }
}

pub(super) struct Timings {
    pub(super) latencies: Vec<Duration>,
    pub(super) client_user_cpu: Duration,
    pub(super) client_system_cpu: Duration,
    pub(super) client_instructions: Option<u64>,
}

pub(super) fn elapsed_after_query<T>(start: Instant, result: T) -> Duration {
    let rows = std::hint::black_box(result);
    let elapsed = start.elapsed();
    drop(rows);
    elapsed
}
