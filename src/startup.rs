//! Starting with Windows, and not starting twice.

use std::ffi::c_void;
use std::path::Path;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, GetLastError, HANDLE,
};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::{HSTRING, PCWSTR, Result, w};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: PCWSTR = w!("BatteryHud");

/// The entry that makes Windows start a program when the user signs in.
pub struct Autostart {
    key: HSTRING,
    command: HSTRING,
}

impl Autostart {
    pub fn new(key: &str, program: &Path) -> Self {
        Self { key: key.into(), command: format!("\"{}\"", program.display()).into() }
    }

    pub fn for_this_program() -> std::io::Result<Self> {
        Ok(Self::new(RUN_KEY, &std::env::current_exe()?))
    }

    /// False when the entry starts a copy of the program in another folder.
    pub fn is_on(&self) -> bool {
        let mut buffer = vec![0u16; self.command.len() + 1];
        let mut bytes = self.bytes();
        let result = unsafe {
            let buffer = Some(buffer.as_mut_ptr() as *mut c_void);
            RegGetValueW(HKEY_CURRENT_USER, &self.key, VALUE, RRF_RT_REG_SZ, None, buffer, Some(&mut bytes))
        };
        // A longer entry does not fit in the buffer and gives an error, so it counts as another one.
        result == ERROR_SUCCESS && buffer[..self.command.len()] == self.command[..] && bytes == self.bytes()
    }

    pub fn set(&self, on: bool) -> Result<()> {
        let result = unsafe {
            if on {
                let text = Some(self.command.as_ptr() as *const c_void);
                RegSetKeyValueW(HKEY_CURRENT_USER, &self.key, VALUE, REG_SZ.0, text, self.bytes())
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, &self.key, VALUE)
            }
        };
        if !on && result == ERROR_FILE_NOT_FOUND { Ok(()) } else { result.ok() }
    }

    /// The size of the command including the zero that ends it.
    fn bytes(&self) -> u32 {
        ((self.command.len() + 1) * size_of::<u16>()) as u32
    }
}

/// Held while the program runs.
pub struct OnlyCopy(HANDLE);

/// Returns None when another copy is already running.
pub fn only_copy(name: &str) -> Option<OnlyCopy> {
    unsafe {
        let handle = CreateMutexW(None, false, &HSTRING::from(name)).ok()?;
        let copy = OnlyCopy(handle);
        (GetLastError() != ERROR_ALREADY_EXISTS).then_some(copy)
    }
}

impl Drop for OnlyCopy {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
