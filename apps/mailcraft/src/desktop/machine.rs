//! Promail: what this computer has (its processors, its memory, whether the window draws on the
//! processor), looked at once at start, for the profile of how much of it Promail takes
//! (`mailcraft_model::load`).

use mailcraft_engine::model::load::Machine;

/// The computer, as found now.
pub(crate) fn detect() -> Machine {
    let cpus = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    let (memory_mb, free_mb) = memory();
    Machine {
        cpus,
        memory_mb,
        free_mb,
        software_graphics: software_graphics(),
        basic_graphics: crate::window::renderer::chosen() == crate::window::renderer::Choice::OpenGl,
    }
}

/// Memory in all and free, in MB.
#[cfg(windows)]
fn memory() -> (Option<u64>, Option<u64>) {
    match winsafe::GlobalMemoryStatusEx() {
        Ok(m) => (Some(m.ullTotalPhys >> 20), Some(m.ullAvailPhys >> 20)),
        Err(_) => (None, None),
    }
}

#[cfg(target_os = "linux")]
fn memory() -> (Option<u64>, Option<u64>) {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    meminfo(&text)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn memory() -> (Option<u64>, Option<u64>) {
    (None, None)
}

/// `MemTotal` and `MemAvailable` of Linux's `/proc/meminfo` (in kB there), in MB.
#[cfg(any(target_os = "linux", test))]
fn meminfo(text: &str) -> (Option<u64>, Option<u64>) {
    let field = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name))
            .and_then(|rest| rest.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
            .map(|kb| kb >> 10)
    };
    (field("MemTotal:"), field("MemAvailable:"))
}

/// Whether the window draws on the processor: Windows' software renderer (WARP) or a fallback
/// adapter asked for, Mesa's software renderer, or the adapter the window was given being one.
fn software_graphics() -> bool {
    let set = |v: &str| std::env::var_os(v).is_some_and(|x| !x.is_empty() && x != "0");
    set("WGPU_FORCE_FALLBACK_ADAPTER") || set("LIBGL_ALWAYS_SOFTWARE") || crate::window::graphics::software_adapter()
}

#[cfg(test)]
mod tests {
    #[test]
    fn linux_memory_reads() {
        let text = "MemTotal:        3995028 kB\nMemFree:          123 kB\nMemAvailable:    2048000 kB\n";
        assert_eq!(super::meminfo(text), (Some(3901), Some(2000)));
        assert_eq!(super::meminfo(""), (None, None));
    }

    #[test]
    fn the_computer_is_found() {
        let m = super::detect();
        assert!(m.cpus >= 1);
    }
}
