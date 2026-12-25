//! The memory a plugin's process shares with Musi-Co, and how each side tells the other that a block is ready.
use musico_core::voice::BLOCK;
use std::io;
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::time::{Duration, Instant};

pub const NOTES: usize = 256;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RawNote { pub at: u32, pub on: u32, pub pitch: u32, pub vel: f32 }
/// Who may touch `body`: the plugin's process from the moment `req` changes until it sets `done` to the same number, otherwise Musi-Co.
#[repr(C)]
pub struct Block { pub req: AtomicU32, pub done: AtomicU32, pub ok: AtomicU32, pub awake: AtomicU32,
    /// How many samples the plugin's sound comes late.
    pub late: AtomicU32, spare: AtomicU32, pub body: Body }
#[repr(C)]
pub struct Body { pub n: u32, pub playing: u32, pub has_in: u32, pub spare: u32, pub bpm: f64, pub beat: f64, pub notes: [RawNote; NOTES], pub input: [[f32; BLOCK]; 2], pub output: [[f32; BLOCK]; 2] }

pub struct Shm { at: *mut Block, os: os::Handles }
// SAFETY: the memory lives as long as the Shm; the counters are atomic and `body` belongs to one side at a time (see Block).
unsafe impl Send for Shm {}
unsafe impl Sync for Shm {}

#[derive(Clone, Copy)]
pub enum Bell { Request, Done }

impl Shm {
    pub fn create(name: &str) -> io::Result<Shm> { let (at, os) = os::map(name, true)?; Ok(Shm { at: at.cast(), os }) }
    pub fn open(name: &str) -> io::Result<Shm> { let (at, os) = os::map(name, false)?; Ok(Shm { at: at.cast(), os }) }
    pub fn head(&self) -> &Block {
        // SAFETY: mapped with at least the size of a Block, zeroed when made (all zero is a valid Block); only the atomics are read through this.
        unsafe { &*self.at }
    }
    /// # Safety
    /// Only for the side whose turn it is.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn body(&self) -> &mut Body { unsafe { &mut *std::ptr::addr_of_mut!((*self.at).body) } }
    fn word(&self, b: Bell) -> &AtomicU32 { match b { Bell::Request => &self.head().req, Bell::Done => &self.head().done } }
    pub fn ring(&self, b: Bell, v: u32) { self.word(b).store(v, Release); self.os.wake(b, self.word(b)); }
    /// Waits until the word is no longer `old`. False when that takes longer than `limit`.
    pub fn wait(&self, b: Bell, old: u32, limit: Duration) -> bool {
        let w = self.word(b);
        for _ in 0..600 { if w.load(Acquire) != old { return true; } std::hint::spin_loop(); }
        let end = Instant::now() + limit;
        loop {
            if w.load(Acquire) != old { return true; }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() { return false; }
            self.os.sleep(b, w, old, left);
        }
    }
}
impl Drop for Shm { fn drop(&mut self) { self.os.unmap(self.at.cast(), size_of::<Block>()); } }

#[cfg(windows)]
mod os {
    use super::*;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::Memory::*;
    use windows_sys::Win32::System::Threading::*;
    pub struct Handles { map: HANDLE, bells: [HANDLE; 2] }
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    pub fn map(name: &str, new: bool) -> io::Result<(*mut u8, Handles)> {
        let n = wide(&format!("Local\\{name}"));
        // SAFETY: plain Win32 calls with names that live through them; every result is checked and closed again on failure by Drop.
        unsafe {
            let map = if new { CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, size_of::<Block>() as u32, n.as_ptr()) } else { OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, n.as_ptr()) };
            if map.is_null() { return Err(io::Error::last_os_error()); }
            let bell = |k: &str| CreateEventW(std::ptr::null(), 0, 0, wide(&format!("Local\\{name}-{k}")).as_ptr());
            let h = Handles { map, bells: [bell("a"), bell("b")] };
            if h.bells.iter().any(|b| b.is_null()) { let e = io::Error::last_os_error(); h.unmap(std::ptr::null_mut(), 0); return Err(e); }
            let v = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, size_of::<Block>()).Value;
            if v.is_null() { let e = io::Error::last_os_error(); h.unmap(v.cast(), 0); return Err(e); }
            Ok((v.cast(), h))
        }
    }
    impl Handles {
        pub fn wake(&self, b: Bell, _: &AtomicU32) {
            // SAFETY: an event handle that is open as long as self.
            unsafe { SetEvent(self.bells[b as usize]); }
        }
        pub fn sleep(&self, b: Bell, _: &AtomicU32, _: u32, t: Duration) {
            // SAFETY: as above.
            unsafe { WaitForSingleObject(self.bells[b as usize], t.as_millis().clamp(1, 60_000) as u32); }
        }
        pub fn unmap(&self, at: *mut u8, _: usize) {
            // SAFETY: called once, from Drop or before the Shm exists.
            unsafe {
                if !at.is_null() { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: at.cast::<c_void>() }); }
                for h in [self.map, self.bells[0], self.bells[1]] { if !h.is_null() { CloseHandle(h); } }
            }
        }
    }
}

#[cfg(unix)]
mod os {
    use super::*;
    use std::os::fd::AsRawFd;
    use std::path::PathBuf;
    pub struct Handles { file: Option<PathBuf> }
    pub fn map(name: &str, new: bool) -> io::Result<(*mut u8, Handles)> {
        let dir = PathBuf::from("/dev/shm");
        let path = if dir.is_dir() { dir } else { std::env::temp_dir() }.join(name);
        let f = std::fs::OpenOptions::new().read(true).write(true).create_new(new).open(&path)?;
        if new { f.set_len(size_of::<Block>() as u64)?; }
        // SAFETY: a fresh shared mapping of a file that is at least this long.
        let at = unsafe { libc::mmap(std::ptr::null_mut(), size_of::<Block>(), libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, f.as_raw_fd(), 0) };
        if at == libc::MAP_FAILED { return Err(io::Error::last_os_error()); }
        // both sides have it now: the name is not needed any more
        if !new { let _ = std::fs::remove_file(&path); }
        Ok((at.cast(), Handles { file: new.then_some(path) }))
    }
    impl Handles {
        pub fn wake(&self, _: Bell, w: &AtomicU32) {
            #[cfg(target_os = "linux")]
            // SAFETY: the word is in the shared memory and outlives the call.
            unsafe { libc::syscall(libc::SYS_futex, w.as_ptr(), libc::FUTEX_WAKE, 1); }
            #[cfg(not(target_os = "linux"))]
            let _ = w;
        }
        pub fn sleep(&self, _: Bell, w: &AtomicU32, old: u32, t: Duration) {
            #[cfg(target_os = "linux")]
            // SAFETY: as above.
            unsafe {
                let ts = libc::timespec { tv_sec: t.as_secs() as _, tv_nsec: t.subsec_nanos() as _ };
                libc::syscall(libc::SYS_futex, w.as_ptr(), libc::FUTEX_WAIT, old, &ts);
            }
            #[cfg(not(target_os = "linux"))]
            { let _ = (w, old); std::thread::sleep(t.min(Duration::from_micros(200))); }
        }
        pub fn unmap(&self, at: *mut u8, len: usize) {
            // SAFETY: called once, from Drop, with what mmap gave.
            unsafe { libc::munmap(at.cast(), len); }
            if let Some(f) = &self.file { let _ = std::fs::remove_file(f); }
        }
    }
}
