//! Promail: Windows' Data Protection API (`CryptUnprotectData`), to open what another program
//! protected for this Windows user (Outlook's saved account passwords, read when importing its
//! accounts). It opens only what this user's own session protected; nothing leaves this computer.
#![allow(unsafe_code)]

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData};

/// The largest blob opened (an account password's is a few hundred bytes).
const MAX: usize = 64 * 1024;

/// What `blob` protects, or `None` when this user can't open it (another user's, or damaged).
pub fn unprotect(blob: &[u8]) -> Option<Vec<u8>> {
    if blob.is_empty() || blob.len() > MAX {
        return None;
    }
    let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(blob.len()).ok()?, pbData: blob.as_ptr().cast_mut() };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // SAFETY: `input` points at `blob`, alive and `cbData` bytes long for the call, which only
    // reads it; the optional pointers are null, as the API allows; with UI_FORBIDDEN nothing is
    // shown. On success `output` is a buffer the system allocated, `cbData` bytes long.
    let ok = unsafe { CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output) };
    if ok == 0 || output.pbData.is_null() {
        return None;
    }
    // SAFETY: on success the system's buffer holds `cbData` bytes, copied before it's freed.
    let out = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    // SAFETY: the buffer came from the system's LocalAlloc in this call and is freed once.
    unsafe { LocalFree(output.pbData.cast()) };
    Some(out)
}
