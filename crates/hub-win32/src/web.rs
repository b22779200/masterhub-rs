//! Fetches a small public text over HTTPS with what Windows brings along. Nothing about the user
//! or this program is sent beyond the address itself.
use std::time::Duration;

#[cfg(windows)]
const MOST: usize = 200_000;

/// `None` if it fails, takes longer than about `patience` or is not a short text.
#[cfg(windows)]
pub fn fetch(address: &str, patience: Duration) -> Option<String> {
    let (host, path) = address.strip_prefix("https://")?.split_once('/')?;
    let (host, path) = (host.to_owned(), format!("/{path}"));
    let (send, answer) = std::sync::mpsc::channel();
    // Each step has its own limit, so the whole can take longer than one of them.
    std::thread::spawn(move || send.send(get(&host, &path, patience)));
    answer.recv_timeout(patience).ok()?
}
#[cfg(not(windows))]
pub fn fetch(_: &str, _: Duration) -> Option<String> {
    None
}

#[cfg(windows)]
fn get(host: &str, path: &str, patience: Duration) -> Option<String> {
    use std::ffi::c_void;
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::*;

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle is valid, owned here and closed once.
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
    let own = |handle: *mut c_void| (!handle.is_null()).then_some(Handle(handle));
    let limit = i32::try_from(patience.as_millis()).ok()?;
    let (host, path) = (HSTRING::from(host), HSTRING::from(path));
    // SAFETY: all texts and buffers live longer than the calls, every handle is checked before it
    // is used, and they are closed in the opposite order. Windows checks the certificate.
    unsafe {
        let session = own(WinHttpOpen(
            w!("MasterHub"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, limit, limit, limit, limit).ok()?;
        let port = INTERNET_DEFAULT_HTTPS_PORT;
        let connection = own(WinHttpConnect(session.0, &host, port, 0))?;
        let request = own(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(std::ptr::from_mut(&mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .ok()?;
        if status != 200 {
            return None;
        }
        let mut text = Vec::new();
        let mut part = [0u8; 4096];
        loop {
            let (room, mut read) = (part.len() as u32, 0);
            WinHttpReadData(request.0, part.as_mut_ptr().cast(), room, &mut read).ok()?;
            if read == 0 {
                return String::from_utf8(text).ok();
            }
            text.extend_from_slice(&part[..read as usize]);
            if text.len() > MOST {
                return None;
            }
        }
    }
}
