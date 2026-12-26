//! Brightness of the screens of this computer: external ones over DDC/CI, a built-in one over WMI.
//! Neither needs administrator rights.
//!
//! A screen takes some 60 ms for one value, so a thread sends them and leaves out what is already
//! outdated. The levels are remembered for a while, which keeps a knob that is being turned quick.
use hub_actions::ActionError;

/// Darker than this, a screen can look switched off.
const DARKEST: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    To(u8),
    By(i8),
}
impl Change {
    pub fn apply(self, level: u8) -> u8 {
        let level = match self {
            Self::To(level) => i16::from(level),
            Self::By(step) => i16::from(level) + i16::from(step),
        };
        level.clamp(i16::from(DARKEST), 100) as u8
    }
}

/// The level of every screen that can be changed, in percent.
pub fn levels() -> Vec<u8> {
    #[cfg(windows)]
    {
        native::levels()
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// Changes all screens and says what came of it, before they have really followed.
pub fn change(change: Change) -> Result<String, ActionError> {
    #[cfg(windows)]
    let first = native::change(change);
    #[cfg(not(windows))]
    let first = {
        let _ = change;
        None
    };
    let level: u8 = first.ok_or_else(|| {
        ActionError::Told(hub_lang::tr("這台電腦的螢幕不讓程式調亮度，請用螢幕上的按鈕").into())
    })?;
    Ok(hub_lang::fill("電腦螢幕亮度 {0}%", &[&level]))
}

#[cfg(windows)]
mod native {
    use super::Change;
    use std::sync::{mpsc, Mutex, MutexGuard, OnceLock, PoisonError};
    use std::time::{Duration, Instant};
    use windows::core::{w, BOOL, BSTR, PCWSTR};
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitor, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
    };
    use windows::Win32::Foundation::{HANDLE, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoSetProxyBlanket, CLSCTX_ALL, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
        RPC_C_IMP_LEVEL_IMPERSONATE,
    };
    use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::System::Wmi::{
        IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
        WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_FLAG_RETURN_WBEM_COMPLETE, WBEM_INFINITE,
    };

    /// Somebody can use the buttons of a screen as well.
    const FRESH: Duration = Duration::from_secs(10);

    #[derive(Clone, Copy, PartialEq)]
    struct Level {
        percent: u8,
        /// What DDC/CI calls the darkest and the brightest; `None` for a built-in screen.
        range: Option<(u32, u32)>,
    }
    impl Level {
        fn ddc(low: u32, now: u32, high: u32) -> Option<Self> {
            let whole = high.checked_sub(low).filter(|whole| *whole > 0)?;
            let percent = (now.saturating_sub(low) * 100 + whole / 2) / whole;
            Some(Self {
                percent: percent.min(100) as u8,
                range: Some((low, high)),
            })
        }
    }
    /// In the order of Windows, `None` for a screen that cannot be changed.
    #[derive(Default)]
    struct Desk {
        screens: Vec<Option<Level>>,
        used: Option<Instant>,
    }
    fn desk() -> MutexGuard<'static, Desk> {
        static DESK: Mutex<Desk> = Mutex::new(Desk {
            screens: Vec::new(),
            used: None,
        });
        let mut desk = DESK.lock().unwrap_or_else(PoisonError::into_inner);
        if desk.used.is_none_or(|used| used.elapsed() > FRESH) {
            desk.screens = Screens::open().read();
        }
        desk.used = Some(Instant::now());
        desk
    }

    pub fn levels() -> Vec<u8> {
        let desk = desk();
        desk.screens.iter().flatten().map(|s| s.percent).collect()
    }

    pub fn change(change: Change) -> Option<u8> {
        let mut desk = desk();
        for screen in desk.screens.iter_mut().flatten() {
            screen.percent = change.apply(screen.percent);
        }
        let first = desk.screens.iter().flatten().next()?.percent;
        let wanted = desk.screens.clone();
        drop(desk);
        static WRITER: OnceLock<Option<mpsc::Sender<Vec<Option<Level>>>>> = OnceLock::new();
        let writer = WRITER.get_or_init(|| {
            let (sender, receiver) = mpsc::channel::<Vec<Option<Level>>>();
            let name = std::thread::Builder::new().name("screen-brightness".into());
            name.spawn(move || {
                while let Ok(mut wanted) = receiver.recv() {
                    while let Ok(newer) = receiver.try_recv() {
                        wanted = newer;
                    }
                    Screens::open().write(&wanted);
                }
            })
            .ok()
            .map(|_| sender)
        });
        writer.as_ref()?.send(wanted).ok()?;
        Some(first)
    }

    struct Screens(Vec<HANDLE>);
    impl Drop for Screens {
        fn drop(&mut self) {
            for screen in &self.0 {
                // SAFETY: The handle came from GetPhysicalMonitorsFromHMONITOR and is used up here.
                let _ = unsafe { DestroyPhysicalMonitor(*screen) };
            }
        }
    }
    impl Screens {
        fn open() -> Self {
            unsafe extern "system" fn note(
                monitor: HMONITOR,
                _: HDC,
                _: *mut RECT,
                list: LPARAM,
            ) -> BOOL {
                // SAFETY: It is the list below, which outlives the enumeration.
                unsafe { (*(list.0 as *mut Vec<HMONITOR>)).push(monitor) };
                true.into()
            }
            let (mut monitors, mut all) = (Vec::<HMONITOR>::new(), Vec::new());
            // SAFETY: The callback runs only during the call. Every array has the size asked for.
            unsafe {
                let list = LPARAM(&raw mut monitors as isize);
                let _ = EnumDisplayMonitors(None, None, Some(note), list);
                for monitor in monitors {
                    let mut count = 0;
                    if GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).is_err() {
                        continue;
                    }
                    let mut some = vec![PHYSICAL_MONITOR::default(); count as usize];
                    if GetPhysicalMonitorsFromHMONITOR(monitor, &mut some).is_ok() {
                        all.extend(some.iter().map(|m| m.hPhysicalMonitor));
                    }
                }
            }
            Self(all)
        }
        fn read(&self) -> Vec<Option<Level>> {
            // There is at most one built-in screen, and it does not know DDC/CI.
            let mut built_in = None;
            let read = |screen: &HANDLE| {
                let (mut low, mut now, mut high) = (0, 0, 0);
                // SAFETY: The handle is open and the results are written to local variables.
                let ok = unsafe { GetMonitorBrightness(*screen, &mut low, &mut now, &mut high) };
                if ok != 0 {
                    return Level::ddc(low, now, high);
                }
                let level = built_in.get_or_insert_with(BuiltIn::level).take();
                level.map(|percent| Level {
                    percent,
                    range: None,
                })
            };
            self.0.iter().map(read).collect()
        }
        fn write(&self, wanted: &[Option<Level>]) {
            // One was plugged in or out: the next change looks again.
            if wanted.len() != self.0.len() {
                return;
            }
            for (screen, level) in self.0.iter().zip(wanted) {
                match level {
                    Some(Level {
                        percent,
                        range: Some((low, high)),
                    }) => {
                        let value = low + ((high - low) * u32::from(*percent) + 50) / 100;
                        // SAFETY: The handle is open.
                        unsafe { SetMonitorBrightness(*screen, value) };
                    }
                    Some(Level { percent, .. }) => drop(BuiltIn::set(*percent)),
                    None => (),
                }
            }
        }
    }

    struct BuiltIn {
        // Before the guard, because it has to go first.
        wmi: IWbemServices,
        _com: crate::audio_endpoints::native::ComGuard,
    }
    impl BuiltIn {
        fn open() -> Option<Self> {
            let com = crate::audio_endpoints::native::ComGuard::new().ok()?;
            let none = BSTR::new();
            // SAFETY: COM is initialized on this thread, and the interface goes before the guard.
            unsafe {
                let locator: IWbemLocator =
                    CoCreateInstance(&WbemLocator, None, CLSCTX_ALL).ok()?;
                let place = BSTR::from("ROOT\\WMI");
                let wmi = locator
                    .ConnectServer(&place, &none, &none, &none, 0, &none, None)
                    .ok()?;
                CoSetProxyBlanket(
                    &wmi,
                    RPC_C_AUTHN_WINNT,
                    RPC_C_AUTHZ_NONE,
                    PCWSTR::null(),
                    RPC_C_AUTHN_LEVEL_CALL,
                    RPC_C_IMP_LEVEL_IMPERSONATE,
                    None,
                    EOAC_NONE,
                )
                .ok()?;
                Some(Self { wmi, _com: com })
            }
        }
        fn first(&self, class: &str) -> Option<IWbemClassObject> {
            let query = format!("SELECT * FROM {class} WHERE Active = TRUE");
            let how = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
            let mut found = [None];
            // SAFETY: The result is written to a local array of the size that is passed.
            unsafe {
                let (language, query) = (BSTR::from("WQL"), BSTR::from(query));
                let all = self.wmi.ExecQuery(&language, &query, how, None).ok()?;
                let _ = all.Next(WBEM_INFINITE, &mut found, &mut 0);
            }
            found[0].take()
        }
        fn value(object: &IWbemClassObject, name: PCWSTR) -> Option<VARIANT> {
            let mut value = VARIANT::default();
            // SAFETY: The value is written to a local variable, which frees it.
            unsafe { object.Get(name, 0, &mut value, None, None) }.ok()?;
            Some(value)
        }
        fn level() -> Option<u8> {
            let wmi = Self::open()?;
            let value = Self::value(&wmi.first("WmiMonitorBrightness")?, w!("CurrentBrightness"))?;
            // SAFETY: The type is checked by the conversion, except for a byte.
            let byte = unsafe {
                let inner = &value.Anonymous.Anonymous;
                (inner.vt == windows::Win32::System::Variant::VT_UI1).then(|| inner.Anonymous.bVal)
            };
            byte.or_else(|| u32::try_from(&value).ok()?.try_into().ok())
        }
        fn set(percent: u8) -> Option<()> {
            const CLASS: &str = "WmiMonitorBrightnessMethods";
            let wmi = Self::open()?;
            let screen = wmi.first(CLASS)?;
            let path = BSTR::try_from(&Self::value(&screen, w!("__PATH"))?).ok()?;
            // SAFETY: All results are written to local variables; the names are constants.
            unsafe {
                let mut class = None;
                let plain = WBEM_FLAG_RETURN_WBEM_COMPLETE;
                wmi.wmi
                    .GetObject(&BSTR::from(CLASS), plain, None, Some(&mut class), None)
                    .ok()?;
                let (mut asks, name) = (None, w!("WmiSetBrightness"));
                class?
                    .GetMethod(name, 0, &mut asks, std::ptr::null_mut())
                    .ok()?;
                let ask = asks?.SpawnInstance(0).ok()?;
                let number = |n: i32| VARIANT::from(n);
                ask.Put(w!("Timeout"), 0, &number(0), 0).ok()?;
                ask.Put(w!("Brightness"), 0, &number(i32::from(percent)), 0)
                    .ok()?;
                let method = BSTR::from("WmiSetBrightness");
                wmi.wmi
                    .ExecMethod(&path, &method, plain, None, &ask, None, None)
                    .ok()
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn percent_is_of_what_the_screen_can_do() {
            let level = |low, now, high| Level::ddc(low, now, high).map(|l| l.percent);
            assert_eq!(level(0, 43, 100), Some(43));
            assert_eq!(level(20, 45, 70), Some(50));
            assert_eq!(level(0, 9, 0), None);
        }
        /// Only looks.
        #[test]
        fn looking_at_the_screens_does_no_harm() {
            assert!(levels().iter().all(|level| *level <= 100));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Change::{By, To};
    #[test]
    fn a_screen_never_goes_dark_completely() {
        assert_eq!([To(0), To(55), To(200)].map(|c| c.apply(50)), [5, 55, 100]);
        assert_eq!([By(-100), By(5), By(80)].map(|c| c.apply(50)), [5, 55, 100]);
    }
}
