//! Temperatures and load of this computer, as far as Windows tells them without administrator
//! rights and without a driver, and the time of day.

/// In °C and percent; `None` for what this computer does not tell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Readings {
    /// Of the thermal zone of the mainboard, which follows the processor but is not one of its cores.
    pub cpu_temperature: Option<u8>,
    pub gpu_temperature: Option<u8>,
    pub cpu_load: Option<u8>,
    pub gpu_load: Option<u8>,
    pub memory: Option<u8>,
    /// Bytes in a second.
    pub download: Option<u32>,
    pub upload: Option<u32>,
    pub disk: Option<Disk>,
}

/// What is free on the drive that Windows is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disk {
    /// Counted as Windows shows it, 1024 × 1024 × 1024 bytes.
    pub free_gb: u16,
    pub free_percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub month: u8,
    pub day: u8,
    /// 0 is Sunday.
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
}

#[cfg(windows)]
pub use native::{clock, clock_at, Sensors};

#[cfg(not(windows))]
pub fn clock() -> Clock {
    Clock {
        month: 1,
        day: 1,
        weekday: 0,
        hour: 0,
        minute: 0,
    }
}
#[cfg(not(windows))]
pub fn clock_at(_: u64) -> Option<Clock> {
    None
}
#[cfg(not(windows))]
#[derive(Default)]
pub struct Sensors;
#[cfg(not(windows))]
impl Sensors {
    pub fn open() -> Self {
        Self
    }
    pub fn read(&mut self, _: bool) -> Readings {
        Readings::default()
    }
}

#[cfg(windows)]
mod native {
    use super::{Clock, Disk, Readings};
    use std::ffi::c_void;
    use std::time::Instant;
    use windows::core::{s, w, PCSTR, PCWSTR};
    use windows::Win32::Foundation::{FreeLibrary, FILETIME, HMODULE, SYSTEMTIME};
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    };
    use windows::Win32::System::SystemInformation::{
        GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
    };
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

    pub fn clock() -> Clock {
        // SAFETY: Takes nothing and returns a value.
        read(unsafe { GetLocalTime() })
    }
    fn read(time: SYSTEMTIME) -> Clock {
        Clock {
            month: time.wMonth as u8,
            day: time.wDay as u8,
            weekday: time.wDayOfWeek as u8,
            hour: time.wHour as u8,
            minute: time.wMinute as u8,
        }
    }

    /// What the clock of this computer shows at a moment, in milliseconds since 1970.
    pub fn clock_at(moment: u64) -> Option<Clock> {
        let ticks = moment
            .checked_add(11_644_473_600_000)?
            .checked_mul(10_000)?;
        let moment = FILETIME {
            dwLowDateTime: ticks as u32,
            dwHighDateTime: (ticks >> 32) as u32,
        };
        let (mut world, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        // SAFETY: All of them are local variables.
        unsafe {
            FileTimeToSystemTime(&moment, &mut world).ok()?;
            SystemTimeToTzSpecificLocalTime(None, &world, &mut here).ok()?;
        }
        Some(read(here))
    }

    fn disk() -> Option<Disk> {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let folder = windows::core::HSTRING::from(format!("{drive}\\"));
        let (mut free, mut whole) = (0u64, 0u64);
        // SAFETY: The path lives until the call returns, and the numbers are local variables.
        unsafe { GetDiskFreeSpaceExW(&folder, None, Some(&mut whole), Some(&mut free)) }.ok()?;
        Some(Disk {
            free_gb: u16::try_from(free >> 30).unwrap_or(u16::MAX),
            free_percent: (free.saturating_mul(100) / whole.max(1)).min(100) as u8,
        })
    }

    struct Counters {
        query: PDH_HQUERY,
        zones: Option<PDH_HCOUNTER>,
        load: Option<PDH_HCOUNTER>,
    }
    impl Counters {
        fn open() -> Option<Self> {
            let mut query = PDH_HQUERY::default();
            // SAFETY: The handle is written to a local variable and closed on drop.
            if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
                return None;
            }
            let add = |path| {
                let mut counter = PDH_HCOUNTER::default();
                // SAFETY: The query is open and the path is a constant.
                let status = unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) };
                (status == 0).then_some(counter)
            };
            let counters = Self {
                query,
                zones: add(w!(
                    "\\Thermal Zone Information(*)\\High Precision Temperature"
                )),
                load: add(w!("\\Processor Information(_Total)\\% Processor Utility")),
            };
            // The load is the difference between two looks.
            unsafe { PdhCollectQueryData(query) };
            Some(counters)
        }
        fn values(counter: Option<PDH_HCOUNTER>) -> Vec<f64> {
            let Some(counter) = counter else {
                return Vec::new();
            };
            let (mut bytes, mut count) = (0, 0);
            // SAFETY: The first call only asks for the size. The buffer of the second one is that
            // large, aligned for its items, and lives until the values are copied.
            unsafe {
                PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None);
                let items = bytes as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1;
                let mut buffer = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); items];
                bytes = (items * size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) as u32;
                let status = PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut count,
                    Some(buffer.as_mut_ptr()),
                );
                if status != 0 {
                    return Vec::new();
                }
                let valid = buffer.iter().take(count as usize);
                let valid = valid.filter(|item| item.FmtValue.CStatus <= 1);
                valid
                    .map(|item| item.FmtValue.Anonymous.doubleValue)
                    .collect()
            }
        }
    }
    impl Drop for Counters {
        fn drop(&mut self) {
            // SAFETY: It was opened by this type.
            unsafe { PdhCloseQuery(self.query) };
        }
    }

    /// NVIDIA's own library, which comes with the driver.
    struct Nvidia {
        library: HMODULE,
        card: *mut c_void,
        temperature: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
        load: unsafe extern "C" fn(*mut c_void, *mut [u32; 2]) -> i32,
        shutdown: unsafe extern "C" fn() -> i32,
    }
    // SAFETY: The library may be used from every thread, and the card is only its handle.
    unsafe impl Send for Nvidia {}
    impl Nvidia {
        fn open() -> Option<Self> {
            // SAFETY: Only the folder of Windows is searched. The types are those of nvml.h.
            unsafe {
                let library =
                    LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                let opened = (|| {
                    let find = |name: PCSTR| GetProcAddress(library, name);
                    type Call = unsafe extern "system" fn() -> isize;
                    let init = std::mem::transmute::<Call, unsafe extern "C" fn() -> i32>(find(
                        s!("nvmlInit_v2"),
                    )?);
                    let first = std::mem::transmute::<
                        Call,
                        unsafe extern "C" fn(u32, *mut *mut c_void) -> i32,
                    >(find(s!("nvmlDeviceGetHandleByIndex_v2"))?);
                    let mut nvidia = std::mem::ManuallyDrop::new(Self {
                        library,
                        card: std::ptr::null_mut(),
                        temperature: std::mem::transmute::<
                            Call,
                            unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
                        >(find(s!(
                            "nvmlDeviceGetTemperature"
                        ))?),
                        load: std::mem::transmute::<
                            Call,
                            unsafe extern "C" fn(*mut c_void, *mut [u32; 2]) -> i32,
                        >(find(s!("nvmlDeviceGetUtilizationRates"))?),
                        shutdown: std::mem::transmute::<Call, unsafe extern "C" fn() -> i32>(find(
                            s!("nvmlShutdown"),
                        )?),
                    });
                    if init() != 0 {
                        return None;
                    }
                    if first(0, &mut nvidia.card) != 0 {
                        (nvidia.shutdown)();
                        return None;
                    }
                    Some(nvidia)
                })();
                if opened.is_none() {
                    let _ = FreeLibrary(library);
                }
                opened.map(std::mem::ManuallyDrop::into_inner)
            }
        }
        fn read(&self) -> (Option<u8>, Option<u8>) {
            let (mut degrees, mut load) = (0, [0; 2]);
            // SAFETY: The card is valid until the shutdown, and the results are local.
            let (warm, busy) = unsafe {
                (
                    (self.temperature)(self.card, 0, &mut degrees),
                    (self.load)(self.card, &mut load),
                )
            };
            let small = |n: u32| u8::try_from(n).ok();
            (
                (warm == 0).then(|| small(degrees)).flatten(),
                (busy == 0).then(|| small(load[0])).flatten(),
            )
        }
    }
    impl Drop for Nvidia {
        fn drop(&mut self) {
            // SAFETY: Nothing of the library is used afterwards.
            unsafe {
                (self.shutdown)();
                let _ = FreeLibrary(self.library);
            }
        }
    }

    /// What all network cards received and sent since they were started. The virtual ones pass on
    /// what a real one has counted already.
    fn traffic() -> Option<(u64, u64)> {
        const HARDWARE: u8 = 1;
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        // SAFETY: Windows allocates the table, which holds as many rows as it says and is given
        // back after the sum is taken.
        unsafe {
            if GetIfTable2(&mut table).is_err() || table.is_null() {
                return None;
            }
            let rows =
                std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
            let real = rows
                .iter()
                .filter(|row| row.InterfaceAndOperStatusFlags._bitfield & HARDWARE != 0);
            let sum = real.fold((0u64, 0u64), |(down, up), row| {
                (
                    down.wrapping_add(row.InOctets),
                    up.wrapping_add(row.OutOctets),
                )
            });
            FreeMibTable(table.cast());
            Some(sum)
        }
    }

    /// Keeps open what is needed for reading. Dropped, it lets the graphics card sleep again.
    #[derive(Default)]
    pub struct Sensors {
        counters: Option<Counters>,
        nvidia: Option<Option<Nvidia>>,
        /// The latest count and when it was taken.
        traffic: Option<(Instant, u64, u64)>,
    }
    // SAFETY: The handles are used by one thread at a time.
    unsafe impl Send for Sensors {}
    impl Sensors {
        pub fn open() -> Self {
            Self {
                counters: Counters::open(),
                nvidia: None,
                traffic: traffic().map(|(down, up)| (Instant::now(), down, up)),
            }
        }
        /// `graphics`: only then is the graphics card asked, which can wake it up.
        pub fn read(&mut self, graphics: bool) -> Readings {
            let mut readings = Readings::default();
            if let Some(counters) = &self.counters {
                // SAFETY: The query is open.
                unsafe { PdhCollectQueryData(counters.query) };
                // In tenths of a kelvin. Zones without a sensor say zero or something impossible.
                let zones = Counters::values(counters.zones);
                let zones = zones.into_iter().map(|t| t / 10.0 - 273.15);
                let zones = zones.filter(|t| (5.0..=125.0).contains(t));
                readings.cpu_temperature = zones.reduce(f64::max).map(|t| t.round() as u8);
                let load = Counters::values(counters.load).first().copied();
                readings.cpu_load = load.map(|n| n.clamp(0.0, 100.0).round() as u8);
            }
            if graphics {
                let nvidia = self.nvidia.get_or_insert_with(Nvidia::open);
                if let Some(nvidia) = nvidia {
                    (readings.gpu_temperature, readings.gpu_load) = nvidia.read();
                }
            } else {
                self.nvidia = None;
            }
            let (before, now) = (self.traffic.take(), Instant::now());
            self.traffic = traffic().map(|(down, up)| (now, down, up));
            if let (Some((then, old_down, old_up)), Some((_, down, up))) = (before, self.traffic) {
                let seconds = now.duration_since(then).as_secs_f64().max(0.05);
                // A card that is gone takes its count with it.
                let speed = |old: u64, new: u64| {
                    Some((new.saturating_sub(old) as f64 / seconds).round() as u32)
                };
                (readings.download, readings.upload) = (speed(old_down, down), speed(old_up, up));
            }
            let mut memory = MEMORYSTATUSEX {
                dwLength: size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            // SAFETY: The structure is local and says its own size.
            if unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok() {
                readings.memory = u8::try_from(memory.dwMemoryLoad).ok();
            }
            readings.disk = disk();
            readings
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn what_this_computer_tells_is_possible() {
            let mut sensors = Sensors::open();
            std::thread::sleep(std::time::Duration::from_millis(300));
            let now = sensors.read(true);
            println!("{now:?} {:?}", clock());
            for percent in [now.cpu_load, now.gpu_load, now.memory] {
                assert!(percent.is_none_or(|n| n <= 100));
            }
            assert!(now.memory.is_some_and(|n| n > 0));
            assert!(now.download.is_some() && now.upload.is_some());
            assert!(now.disk.is_some_and(|disk| disk.free_percent <= 100));
            let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            let (before, there) = (clock(), clock_at(time.unwrap().as_millis() as u64));
            assert!(there == Some(before) || there == Some(clock()));
            assert_eq!(clock_at(u64::MAX), None);
            assert!(clock().hour < 24 && clock().weekday < 7 && clock().month > 0);
        }
    }
}
