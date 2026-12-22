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
        read(&self.key, VALUE).is_some_and(|command| command == self.command)
    }

    pub fn set(&self, on: bool) -> Result<()> {
        if on {
            return write(&self.key, VALUE, &self.command);
        }
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &self.key, VALUE) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            result => result.ok(),
        }
    }
}

/// A text of the current user in the registry, or None when there is none.
fn read(key: &HSTRING, name: PCWSTR) -> Option<HSTRING> {
    let mut text = [0u16; 1024];
    let mut bytes = size_of_val(&text) as u32;
    let result = unsafe {
        let text = Some(text.as_mut_ptr() as *mut c_void);
        RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, text, Some(&mut bytes))
    };
    // Windows makes sure that a zero ends it.
    let length = (bytes as usize / size_of::<u16>()).saturating_sub(1);
    (result == ERROR_SUCCESS).then(|| HSTRING::from_wide(&text[..length]))
}

fn write(key: &HSTRING, name: PCWSTR, text: &HSTRING) -> Result<()> {
    let bytes = (text.len() + 1) * size_of::<u16>(); // with the zero that ends it
    let text = Some(text.as_ptr() as *const c_void);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, text, bytes as u32) }.ok()
}

/// Where Windows keeps what the installer wrote about this app.
pub const INSTALLED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\BatteryHud_is1";

/// Puts the version into Windows' list of installed apps, because the app may have updated itself. Does nothing when the
/// installer did not put this copy of the program on the PC.
pub fn tell_version(key: &str, program: &Path, version: &str) {
    let key = key.into();
    let folder = |text: &str| text.trim_end_matches('\\').to_lowercase();
    let installed = read(&key, w!("InstallLocation")).map(|place| folder(&place.to_string_lossy()));
    let this = program.parent().map(|place| folder(&place.to_string_lossy()));
    if installed.is_some() && installed == this {
        let _ = write(&key, w!("DisplayVersion"), &version.into()); // only the list would be wrong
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
