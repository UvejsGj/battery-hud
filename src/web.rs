//! Downloads files with the web functions of Windows, which bring the certificates and the proxy settings.

use std::ffi::c_void;
use std::io;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

/// Nothing that this app downloads is nearly as large.
const LIMIT: usize = 50 * 1024 * 1024;

/// Returns the whole file. Anything else than a complete answer is an error.
pub fn get(url: &str) -> io::Result<Vec<u8>> {
    download(url).map_err(|error| {
        io::Error::other(match error.raw_os_error() {
            Some(code) => format!("{url} could not be downloaded (error {code})."), // most of them have no text
            None => format!("{url} could not be downloaded. {error}"),
        })
    })
}

fn download(url: &str) -> io::Result<Vec<u8>> {
    let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let mut parts = URL_COMPONENTS {
        dwStructSize: size_of::<URL_COMPONENTS>() as u32,
        // This asks for where these parts begin and how long they are.
        dwHostNameLength: u32::MAX,
        dwUrlPathLength: u32::MAX,
        ..Default::default()
    };
    unsafe {
        WinHttpCrackUrl(&url, 0, &mut parts)?;
        let host = HSTRING::from_wide(std::slice::from_raw_parts(parts.lpszHostName.0, parts.dwHostNameLength as usize));
        let path = PCWSTR(parts.lpszUrlPath.0); // up to the end of the address
        let secure = parts.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { Default::default() };

        // They are closed in the opposite order, as Windows wants it.
        let nothing = PCWSTR::null();
        let session = Handle::new(WinHttpOpen(w!("battery-hud"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, nothing, nothing, 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 30_000)?;
        let connection = Handle::new(WinHttpConnect(session.0, &host, parts.nPort, 0))?;
        let request = WinHttpOpenRequest(connection.0, w!("GET"), path, nothing, nothing, std::ptr::null(), flags);
        let request = Handle::new(request)?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;

        let status = number(&request, WINHTTP_QUERY_STATUS_CODE)?;
        if status != 200 {
            return Err(io::Error::other(format!("The server answered with {status}.")));
        }
        let expected = number(&request, WINHTTP_QUERY_CONTENT_LENGTH).ok(); // not every answer has a length

        let mut file = Vec::new();
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let mut length = 0;
            WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut length)?;
            if length == 0 {
                break;
            }
            file.extend_from_slice(&buffer[..length as usize]);
            if file.len() > LIMIT {
                return Err(io::Error::other("The file is too large."));
            }
        }
        if expected.is_some_and(|expected| expected as usize != file.len()) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(file)
    }
}

/// Reads a header that is a number.
unsafe fn number(request: &Handle, header: u32) -> io::Result<u32> {
    let (mut number, mut size) = (0u32, 4);
    let buffer = Some((&raw mut number).cast());
    let header = header | WINHTTP_QUERY_FLAG_NUMBER;
    unsafe { WinHttpQueryHeaders(request.0, header, PCWSTR::null(), buffer, &mut size, std::ptr::null_mut())? };
    Ok(number)
}

struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() { Err(io::Error::last_os_error()) } else { Ok(Self(handle)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}
