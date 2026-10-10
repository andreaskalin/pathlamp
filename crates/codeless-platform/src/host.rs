//! The name of this host.
//!
//! On Unix it is what `gethostname(2)` reports, which is what the
//! `hostname` program prints. On Windows it is the `COMPUTERNAME`
//! variable. Empty when the system does not say.

/// The name of this host, as the operating system reports it; empty
/// when it reports none.
pub fn hostname() -> String {
    imp::hostname()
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
