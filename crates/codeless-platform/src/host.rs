//! The name of this host, and how many threads this process runs.
//!
//! On Unix the name is what `gethostname(2)` reports, which is what the
//! `hostname` program prints. On Windows it is the `COMPUTERNAME`
//! variable. Empty when the system does not say.
//!
//! The thread count is the number of entries of `/proc/self/task` on
//! Linux; other systems have no portable equivalent and give `None`.
//! Tests use it to show that threads end.

/// The name of this host, as the operating system reports it; empty
/// when it reports none.
pub fn hostname() -> String {
    imp::hostname()
}

/// How many threads this process runs, as the operating system counts
/// them; `None` where it cannot say (anywhere but Linux, or when
/// `/proc` is not mounted).
pub fn thread_count() -> Option<usize> {
    threads::count()
}

#[cfg(target_os = "linux")]
mod threads {
    pub fn count() -> Option<usize> {
        let entries = std::fs::read_dir("/proc/self/task").ok()?;
        Some(entries.filter(Result::is_ok).count())
    }
}

#[cfg(not(target_os = "linux"))]
mod threads {
    pub fn count() -> Option<usize> {
        None
    }
}

#[cfg(unix)]
mod imp {
    /// POSIX guarantees host names of up to 255 bytes; Linux allows 64.
    const CAPACITY: usize = 256;

    pub fn hostname() -> String {
        let mut name = [0u8; CAPACITY];
        // SAFETY: `name` is writable for the `CAPACITY` bytes given.
        let result = unsafe { libc::gethostname(name.as_mut_ptr().cast(), CAPACITY) };
        if result != 0 {
            return String::new();
        }
        // A name cut to the buffer need not end with a NUL.
        let end = name.iter().position(|&b| b == 0).unwrap_or(CAPACITY);
        String::from_utf8_lossy(&name[..end]).into_owned()
    }
}

#[cfg(windows)]
mod imp {
    pub fn hostname() -> String {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    }
}
