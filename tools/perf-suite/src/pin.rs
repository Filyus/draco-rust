//! Every step on one logical CPU.
//!
//! The harnesses are single-threaded, and on a processor with more than one
//! kind of core -- this machine's Ryzen AI 7 350 has full and compact ones --
//! the scheduler is free to move that one busy thread to a slower core partway
//! through a step. Both implementations then slow down together, so a cell's
//! ratio survives, but its absolute figures do not, and a table that divides
//! one column's median by the other's mixes cells taken at two speeds. Pinning
//! keeps every cell of a run on the same core.
//!
//! The suite pins itself once its builds are done, so the builds keep the whole
//! machine; the steps it starts afterwards inherit the restriction.

/// Restricts this process, and every process it starts from now on, to the
/// logical CPU numbered `cpu`.
pub fn to_cpu(cpu: u32) -> Result<(), String> {
    sys::to_cpu(cpu).map_err(|error| {
        format!("cannot pin to logical CPU {cpu}: {error}; pass --cpu <n> or --no-pin")
    })
}

#[cfg(windows)]
mod sys {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetProcessAffinityMask(process: isize, mask: usize) -> i32;
    }

    pub fn to_cpu(cpu: u32) -> Result<(), String> {
        let mask = 1usize
            .checked_shl(cpu)
            .ok_or_else(|| "beyond the affinity mask".to_owned())?;
        // SAFETY: `GetCurrentProcess` takes nothing and returns a pseudo-handle
        // that is always valid for the calling process and needs no closing;
        // `SetProcessAffinityMask` reads only the handle and the integer mask.
        let set = unsafe { SetProcessAffinityMask(GetCurrentProcess(), mask) };
        if set == 0 {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(())
        }
    }
}

#[cfg(target_os = "linux")]
mod sys {
    /// `cpu_set_t` is 1,024 bits.
    const WORDS: usize = 16;

    extern "C" {
        fn sched_setaffinity(pid: i32, size: usize, mask: *const u64) -> i32;
    }

    pub fn to_cpu(cpu: u32) -> Result<(), String> {
        let index = cpu as usize;
        if index >= WORDS * 64 {
            return Err("beyond the affinity mask".to_owned());
        }
        let mut mask = [0u64; WORDS];
        mask[index / 64] = 1 << (index % 64);
        // SAFETY: `mask` is a live array of `WORDS` words, exactly the
        // `size_of::<cpu_set_t>()` bytes passed, and is only read; pid 0 is
        // the calling thread, which children of this process inherit from.
        let set = unsafe { sched_setaffinity(0, std::mem::size_of_val(&mask), mask.as_ptr()) };
        if set == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error().to_string())
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod sys {
    pub fn to_cpu(_cpu: u32) -> Result<(), String> {
        Err("this platform has no affinity call here".to_owned())
    }
}
