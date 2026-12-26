//! The programs of this computer: which there are, and starting one.
use hub_actions::ActionError;

/// A program as the Start menu calls it, and what `open` takes for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub program: String,
}

/// Where Windows keeps everything that can be started, apps of the Store included.
#[cfg(windows)]
const FOLDER: &str = "shell:AppsFolder\\";

/// How Windows splits a command line: an argument with blanks or quotes goes in quotes.
#[cfg(any(windows, test))]
fn command_line(args: &[String]) -> String {
    let one = |arg: &String| {
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            return arg.clone();
        }
        let (mut quoted, mut slashes) = (String::from("\""), 0);
        for c in arg.chars() {
            if c == '"' {
                quoted += &"\\".repeat(slashes + 1);
            }
            slashes = if c == '\\' { slashes + 1 } else { 0 };
            quoted.push(c);
        }
        quoted + &"\\".repeat(slashes) + "\""
    };
    args.iter().map(one).collect::<Vec<_>>().join(" ")
}

#[cfg(not(windows))]
pub fn installed() -> Vec<App> {
    Vec::new()
}
#[cfg(not(windows))]
pub fn open(_: &str, _: &[String]) -> Result<(), ActionError> {
    Err(ActionError::ExecutionFailed("only on Windows".into()))
}

#[cfg(not(windows))]
pub fn icon_rgba(_program: &str, _side: u32) -> Option<(u32, u32, Vec<u8>)> {
    None
}

/// Extracts the real application icon (for both Start-menu `shell:AppsFolder\...` apps and
/// regular `.exe` files) as top-down RGBA8 pixels using Windows Shell `IShellItemImageFactory`.
#[cfg(windows)]
pub fn icon_rgba(program: &str, side: u32) -> Option<(u32, u32, Vec<u8>)> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    };

    let program = program.trim().trim_matches('"').to_owned();
    if program.is_empty() {
        return None;
    }
    let side = side.clamp(16, 256) as i32;
    on_own_thread(move || {
        let target = HSTRING::from(&program);
        // SAFETY: COM is initialized on this STA thread and every GDI handle is freed before return.
        unsafe {
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(&target, None).ok()?;
            let hbmp = factory
                .GetImage(
                    SIZE { cx: side, cy: side },
                    SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
                )
                .or_else(|_| factory.GetImage(SIZE { cx: side, cy: side }, SIIGBF_BIGGERSIZEOK))
                .ok()?;

            let mut bmp = BITMAP::default();
            let got = GetObjectW(
                HGDIOBJ(hbmp.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some((&mut bmp as *mut BITMAP).cast()),
            );
            if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
                let _ = DeleteObject(HGDIOBJ(hbmp.0));
                return None;
            }
            let (w, h) = (bmp.bmWidth as u32, bmp.bmHeight as u32);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32), // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
            let dc = CreateCompatibleDC(None);
            let lines = if !dc.is_invalid() {
                let n = GetDIBits(
                    dc,
                    hbmp,
                    0,
                    h,
                    Some(pixels.as_mut_ptr().cast()),
                    &mut info,
                    DIB_RGB_COLORS,
                );
                let _ = DeleteDC(dc);
                n
            } else {
                0
            };
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            if lines == 0 {
                return None;
            }
            // Convert BGRA -> RGBA. If every pixel has alpha 0 (legacy opaque icon), set alpha 255.
            let any_alpha = pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
            for px in pixels.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
                if !any_alpha {
                    px[3] = 255;
                }
            }
            Some((w, h, pixels))
        }
    })
}

/// Everything in the Start menu, sorted by name.
#[cfg(windows)]
pub fn installed() -> Vec<App> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
        KF_FLAG_DEFAULT, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };
    on_own_thread(|| {
        let mut apps = Vec::new();
        // SAFETY: COM is initialized on this thread, and the strings are freed after copying.
        unsafe {
            let folder: IShellItem =
                SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).ok()?;
            let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).ok()?;
            let text = |item: &IShellItem, kind: SIGDN| {
                let raw = item.GetDisplayName(kind).ok()?;
                let text = raw.to_string().ok();
                CoTaskMemFree(Some(raw.0.cast()));
                text.filter(|text| !text.trim().is_empty())
            };
            loop {
                let mut next = [None];
                if all.Next(&mut next, None).is_err() {
                    break;
                }
                let Some(item) = next[0].take() else { break };
                let id = text(&item, SIGDN_PARENTRELATIVEPARSING);
                if let (Some(name), Some(id)) = (text(&item, SIGDN_NORMALDISPLAY), id) {
                    // A link to a website or a manual is no program.
                    if !id.contains("://") {
                        let program = format!("{FOLDER}{id}");
                        apps.push(App { name, program });
                    }
                }
            }
        }
        apps.sort_by_key(|app| app.name.to_lowercase());
        apps.dedup();
        Some(apps)
    })
    .unwrap_or_default()
}

/// Opens a program like a double click does: one from `installed`, or a file or folder by its path.
#[cfg(windows)]
pub fn open(program: &str, args: &[String]) -> Result<(), ActionError> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let failed = |text: &'static str| ActionError::Told(hub_lang::tr(text).into());
    let program = program.trim().trim_matches('"').to_owned();
    let path = std::path::Path::new(&program).to_owned();
    if !program.starts_with(FOLDER) && path.is_absolute() && !path.exists() {
        return Err(failed("找不到這個程式，可能已經移走或移除了"));
    }
    // Many programs look for their files beside themselves.
    let beside = path.parent().filter(|_| path.is_absolute());
    let beside = HSTRING::from(beside.unwrap_or(std::path::Path::new("")).as_os_str());
    let (program, args) = (HSTRING::from(program), HSTRING::from(command_line(args)));
    on_own_thread(move || {
        let some = |text: &HSTRING| {
            if text.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(text.as_ptr())
            }
        };
        // SAFETY: All strings outlive the call.
        let answer = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &program,
                some(&args),
                some(&beside),
                SW_SHOWNORMAL,
            )
        };
        (answer.0 as isize > 32).then_some(())
    })
    .ok_or_else(|| failed("打不開這個程式，請重新選一次"))
}

/// The shell wants a thread with COM as windows use it, which none of the engine's is.
#[cfg(windows)]
fn on_own_thread<T: Send + 'static>(
    work: impl FnOnce() -> Option<T> + Send + 'static,
) -> Option<T> {
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    let run = move || {
        // SAFETY: Balanced below; everything of `work` is gone by then.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
            .ok()
            .ok()?;
        let result = work();
        unsafe { CoUninitialize() };
        result
    };
    std::thread::spawn(run).join().ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arguments_arrive_as_they_were() {
        let line =
            |args: &[&str]| command_line(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>());
        assert_eq!(line(&["--fast", "a b", ""]), r#"--fast "a b" """#);
        assert_eq!(
            line(&[r#"say "x""#, r"C:\a b\"]),
            r#""say \"x\"" "C:\a b\\""#
        );
    }
    #[cfg(windows)]
    #[test]
    fn a_missing_program_is_told_in_plain_words() {
        let error = open(r"C:\masterhub-not-there\a.exe", &[]).unwrap_err();
        assert!(error.to_string().contains("找不到"), "{error}");
        for app in installed() {
            assert!(app.program.starts_with(FOLDER) && !app.name.is_empty());
        }
    }
}
