//! Linux only. A sealed, anonymous image lives until the reply arrives.
//! No file paths, VM handles or pointers are accepted from a program.
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd};

const SEALS: i32 = libc::F_SEAL_WRITE | libc::F_SEAL_SHRINK | libc::F_SEAL_GROW;

pub(super) fn publish(bytes: &[u8]) -> Option<File> {
    // SAFETY: static NUL-terminated name. A successful call yields a new fd.
    let fd = unsafe {
        libc::memfd_create(
            b"astra-image\0".as_ptr().cast(),
            libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING,
        )
    };
    if fd < 0 {
        return None;
    }
    // SAFETY: the freshly created descriptor is transferred exactly once.
    let mut file = unsafe { File::from_raw_fd(fd) };
    file.write_all(bytes).ok()?;
    // SAFETY: valid owned descriptor and integer seal mask.
    if unsafe { libc::fcntl(fd, libc::F_ADD_SEALS, SEALS | libc::F_SEAL_SEAL) } < 0 {
        return None;
    }
    Some(file)
}

pub(super) struct Mapping {
    ptr: std::ptr::NonNull<libc::c_void>,
    len: usize,
}

impl Mapping {
    pub(super) fn open(number: u32, len: usize) -> Option<Self> {
        // SAFETY: getppid takes no arguments.
        let parent = unsafe { libc::getppid() };
        let file = File::open(format!("/proc/{parent}/fd/{number}")).ok()?;
        let fd = file.as_raw_fd();
        // SAFETY: file remains open during verification and mapping.
        let seals = unsafe { libc::fcntl(fd, libc::F_GET_SEALS) };
        if seals < 0 || seals & SEALS != SEALS || file.metadata().ok()?.len() != len as u64 {
            return None;
        }
        // SAFETY: write, growth and truncation are permanently sealed. The
        // protocol bounds len by MAX_IMAGE and maps exactly this file.
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ,
                libc::MAP_SHARED,
                fd,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return None;
        }
        if ptr.is_null() {
            // SAFETY: even a successful address-zero mapping must be released.
            unsafe { libc::munmap(ptr, len) };
            return None;
        }
        Some(Self {
            ptr: std::ptr::NonNull::new(ptr)?,
            len,
        })
    }

    pub(super) fn bytes(&self) -> &[u8] {
        // SAFETY: immutable mapping owned by self, unmapped only on drop.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr().cast(), self.len) }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: exactly the region returned by mmap, never cloned.
        unsafe { libc::munmap(self.ptr.as_ptr(), self.len) };
    }
}
