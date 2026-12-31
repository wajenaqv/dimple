//! One program at a time. Dimple, dimple-cli and apps built on this crate can
//! all be running, and a monitor asked by two of them at once mixes up its
//! answers. Whoever holds the turn talks; the others wait.

use std::marker::PhantomData;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(security: *const u8, owned: i32, name: *const u16) -> isize;
    fn WaitForSingleObject(handle: isize, milliseconds: u32) -> u32;
    fn ReleaseMutex(handle: isize) -> i32;
    fn CloseHandle(handle: isize) -> i32;
}

/// Held from `take` until it's dropped.
pub struct Turn {
    handle: isize,
    held: bool,
    /// Windows wants it given back by the thread that took it, so it can't move to another.
    _here: PhantomData<*const ()>,
}

impl Turn {
    /// Waits for the turn. After ten seconds it goes ahead without: a program
    /// that hangs must not take the others down with it.
    pub fn take() -> Turn {
        let name: Vec<u16> = "Local\\dimple-ddc\0".encode_utf16().collect();
        // 0: it's ours. 0x80: ours as well, the program that had it is gone.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        let held = handle != 0 && matches!(unsafe { WaitForSingleObject(handle, 10_000) }, 0 | 0x80);
        Turn { handle, held, _here: PhantomData }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        unsafe {
            if self.held {
                ReleaseMutex(self.handle);
            }
            if self.handle != 0 {
                CloseHandle(self.handle);
            }
        }
    }
}
