//! Promail: the calling thread below normal priority (`SetThreadPriority`), for the network
//! side's threads on a computer that isn't a strong one: the user's other programs, and the
//! window's own thread, come first when the processors are busy. Windows' own call has no safe
//! wrapper; this is the one block, with its reasoning.
#![allow(unsafe_code)]

use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};

/// This thread below normal priority; whether Windows took it.
pub fn below_normal() -> bool {
    // SAFETY: GetCurrentThread returns a pseudo handle for the calling thread, valid for the
    // calling thread's own calls and never to be closed; SetThreadPriority reads only it and the
    // priority value, a constant Windows defines.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) != 0 }
}
