//! Windows metadata enumeration and bounded overlapped report I/O.
//!
//! No USB strings are requested, even when a handle is opened. Only the
//! existing protocol's output/feature reports can reach this private module.
use super::completion::{self, Pending, Wait, incoming, outgoing};
use super::discovery::{self, MetadataSource};
use super::{HidApi, HidInterface, InputReader, Transport};
use crate::{Error, Result, devices::VENDOR_ID, location};
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
    Foundation::*,
    Storage::FileSystem::*,
    System::{IO::*, Threading::*},
};

/// As long as the library used before waited for an output report.
const OUTPUT_WAIT: Duration = Duration::from_secs(1);
/// It waited for feature reports without a limit. A module that stops answering must not hold
/// the engine, and a slow one must not be given up early.
const FEATURE_WAIT: Duration = Duration::from_secs(3);
// hidclass.h: HID_IN_CTL_CODE(100), HID_OUT_CTL_CODE(100).
// These are OS report delivery operations, not new device protocol commands.
const SET_FEATURE: u32 = (0x0b << 16) | (100 << 2) | 1;
const GET_FEATURE: u32 = (0x0b << 16) | (100 << 2) | 2;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn last_error() -> Error {
    Error::disconnected(std::io::Error::last_os_error())
}

struct Metadata;
impl MetadataSource for Metadata {
    fn interfaces(&mut self) -> Result<Vec<HidInterface>> {
        // CM returns the device interface names already held by Windows.
        // A hotplug can grow the list between size and read; retry finitely.
        unsafe {
            let mut guid = std::mem::zeroed();
            HidD_GetHidGuid(&mut guid);
            for _ in 0..4 {
                let mut length = 0;
                if CM_Get_Device_Interface_List_SizeW(
                    &mut length,
                    &guid,
                    null(),
                    CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
                ) != CR_SUCCESS
                {
                    return Err(Error::backend("cannot size HID interface list"));
                }
                let mut buffer = vec![0u16; length as usize];
                let status = CM_Get_Device_Interface_ListW(
                    &guid,
                    null(),
                    buffer.as_mut_ptr(),
                    length,
                    CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
                );
                if status == CR_BUFFER_SMALL {
                    continue;
                }
                if status != CR_SUCCESS {
                    return Err(Error::backend("cannot list HID interfaces"));
                }
                let mut found = Vec::new();
                for path in buffer.split(|c| *c == 0).filter(|s| !s.is_empty()) {
                    let path = String::from_utf16_lossy(path);
                    let Some(mut interface) = discovery::interface(&path) else {
                        continue;
                    };
                    // HIDClass publishes these properties from its parsed descriptor.
                    interface.usage_page =
                        property(&path, &DEVPKEY_DeviceInterface_HID_UsagePage).unwrap_or(0);
                    interface.usage =
                        property(&path, &DEVPKEY_DeviceInterface_HID_UsageId).unwrap_or(0);
                    interface.release_number =
                        property(&path, &DEVPKEY_DeviceInterface_HID_VersionNumber).unwrap_or(0);
                    let location = location::usb_location(&interface.path);
                    interface.port_chain = location.as_ref().map(|l| l.ports.clone());
                    interface.usb_bus = location.map(|l| l.bus);
                    found.push(interface);
                }
                return Ok(found);
            }
        }
        Err(Error::backend("HID interface list kept changing"))
    }
}

fn property(path: &str, key: &DEVPROPKEY) -> Option<u16> {
    let path = wide(path);
    let (mut kind, mut value, mut length) = (0, 0u32, 4);
    // SAFETY: all pointers describe live, appropriately sized storage.
    let status = unsafe {
        CM_Get_Device_Interface_PropertyW(
            path.as_ptr(),
            key,
            &mut kind,
            (&mut value as *mut u32).cast(),
            &mut length,
            0,
        )
    };
    (status == CR_SUCCESS && length >= 2).then_some(value as u16)
}

pub(super) fn enumerate() -> Result<Vec<HidInterface>> {
    discovery::scan(&mut Metadata)
}

/// Owned Windows handle, never shared across simultaneous operations.
struct Handle(HANDLE);
// SAFETY: ownership moves to one thread; no concurrent access is exposed.
unsafe impl Send for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub(crate) struct RawDevice {
    handle: Handle,
    input_len: usize,
    output_len: usize,
    feature_len: usize,
}

impl RawDevice {
    pub(crate) fn open(_api: &HidApi, interface: &HidInterface) -> Result<Self> {
        if std::env::var_os("MASTERHUB_NO_HARDWARE").is_some() {
            return Err(Error::backend("hardware access disabled"));
        }
        if discovery::ids(&interface.path.to_string_lossy())
            != Some((VENDOR_ID, interface.product_id))
            || crate::ModuleKind::from_product_id(interface.product_id) != Some(interface.kind)
        {
            return Err(Error::backend("invalid module interface"));
        }
        let path = wide(&interface.path.to_string_lossy());
        // SAFETY: NUL-terminated path; handle wrapped immediately on success.
        let raw = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            )
        };
        if raw == INVALID_HANDLE_VALUE {
            return Err(last_error());
        }
        let handle = Handle(raw);
        unsafe {
            let mut attrs: HIDD_ATTRIBUTES = std::mem::zeroed();
            attrs.Size = std::mem::size_of_val(&attrs) as u32;
            // HIDClass answers attributes and preparsed data from its cache.
            // Never call USB string getters here.
            if !HidD_GetAttributes(raw, &mut attrs) {
                return Err(last_error());
            }
            if attrs.VendorID != VENDOR_ID || attrs.ProductID != interface.product_id {
                return Err(Error::backend("device at interface changed"));
            }
            let mut data = 0;
            if !HidD_GetPreparsedData(raw, &mut data) {
                return Err(last_error());
            }
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            let status = HidP_GetCaps(data, &mut caps);
            HidD_FreePreparsedData(data);
            if status != HIDP_STATUS_SUCCESS {
                return Err(Error::backend("cannot parse HID capabilities"));
            }
            if (interface.usage_page != 0 && interface.usage_page != caps.UsagePage)
                || (interface.usage != 0 && interface.usage != caps.Usage)
            {
                return Err(Error::backend("HID collection changed"));
            }
            if caps.InputReportByteLength == 0 || !HidD_SetNumInputBuffers(raw, 64) {
                return Err(Error::backend("cannot prepare HID input queue"));
            }
            Ok(Self {
                handle,
                input_len: caps.InputReportByteLength as usize,
                output_len: caps.OutputReportByteLength as usize,
                feature_len: caps.FeatureReportByteLength as usize,
            })
        }
    }

    pub(crate) fn reader(&self, api: &HidApi, interface: &HidInterface) -> Result<Self> {
        Self::open(api, interface)
    }

    /// One failed command does not end the session: some modules refuse single requests, and the
    /// reader notices by itself when the module is gone.
    fn command(&self, data: &mut [u8], control: Option<u32>, wait: Duration) -> Result<usize> {
        self.transfer(data, control, false, wait)?
            .ok_or_else(|| Error::disconnected("HID command timed out"))
    }

    fn transfer(
        &self,
        data: &mut [u8],
        control: Option<u32>,
        read: bool,
        timeout: Duration,
    ) -> Result<Option<usize>> {
        let length =
            u32::try_from(data.len()).map_err(|_| Error::backend("HID buffer too long"))?;
        // Every operation has its own event and OVERLAPPED. Both and `data`
        // stay alive until completion, including the cancellation path.
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err(last_error());
        }
        let event = Handle(event);
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = event.0;
        let mut bytes = 0;
        // Like HidD_SetFeature, which hands Windows no buffer for an answer.
        let (answer, answer_length) = if control == Some(SET_FEATURE) {
            (null_mut(), 0)
        } else {
            (data.as_mut_ptr().cast(), length)
        };
        let started = unsafe {
            if let Some(control) = control {
                DeviceIoControl(
                    self.handle.0,
                    control,
                    data.as_ptr().cast(),
                    length,
                    answer,
                    answer_length,
                    &mut bytes,
                    &mut overlapped,
                )
            } else if read {
                ReadFile(
                    self.handle.0,
                    data.as_mut_ptr(),
                    length,
                    &mut bytes,
                    &mut overlapped,
                )
            } else {
                WriteFile(
                    self.handle.0,
                    data.as_ptr(),
                    length,
                    &mut bytes,
                    &mut overlapped,
                )
            }
        };
        if started != 0 {
            return Ok(Some(bytes as usize));
        }
        if unsafe { GetLastError() } != ERROR_IO_PENDING {
            return Err(last_error());
        }
        let mut pending = Operation {
            handle: self.handle.0,
            overlapped: &mut overlapped,
        };
        completion::complete(&mut pending, timeout)
    }
}

struct Operation<'a> {
    handle: HANDLE,
    overlapped: &'a mut OVERLAPPED,
}
impl Pending for Operation<'_> {
    fn wait(&mut self, timeout: Duration) -> Wait {
        let ms = u32::try_from(timeout.as_millis())
            .unwrap_or(u32::MAX - 1)
            .min(u32::MAX - 1);
        match unsafe { WaitForSingleObject(self.overlapped.hEvent, ms) } {
            WAIT_OBJECT_0 => Wait::Ready,
            WAIT_TIMEOUT => Wait::Timeout,
            _ => Wait::Failed,
        }
    }
    fn result(&mut self) -> Result<usize> {
        let mut bytes = 0;
        if unsafe { GetOverlappedResult(self.handle, self.overlapped, &mut bytes, 0) } == 0 {
            Err(last_error())
        } else {
            Ok(bytes as usize)
        }
    }
    fn cancel_and_drain(&mut self) -> Result<Option<usize>> {
        unsafe {
            // Cancel only this request: never the reader's other handle.
            CancelIoEx(self.handle, self.overlapped);
            let mut bytes = 0;
            if GetOverlappedResult(self.handle, self.overlapped, &mut bytes, 1) != 0 {
                return Ok(Some(bytes as usize));
            }
            if GetLastError() == ERROR_OPERATION_ABORTED {
                Ok(None)
            } else {
                Err(last_error())
            }
        }
    }
}

impl InputReader for RawDevice {
    fn read_input(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize> {
        Transport::read_input(self, buf, timeout)
    }
}
impl Transport for RawDevice {
    fn read_input(&self, buf: &mut [u8], timeout: Duration) -> Result<usize> {
        let mut data = vec![0; self.input_len];
        let len = self.transfer(&mut data, None, true, timeout)?.unwrap_or(0);
        Ok(incoming(&data[..len], buf))
    }
    fn write_output(&self, report: &[u8]) -> Result<()> {
        let mut data = outgoing(report, self.output_len)?;
        self.command(&mut data, None, OUTPUT_WAIT).map(|_| ())
    }
    fn get_feature(&self, buf: &mut [u8]) -> Result<usize> {
        let mut data = outgoing(buf, self.feature_len)?;
        let len = self.command(&mut data, Some(GET_FEATURE), FEATURE_WAIT)?;
        let len = len.min(buf.len());
        buf[..len].copy_from_slice(&data[..len]);
        Ok(len)
    }
    fn send_feature(&self, report: &[u8]) -> Result<()> {
        let mut data = outgoing(report, self.feature_len)?;
        self.command(&mut data, Some(SET_FEATURE), FEATURE_WAIT)
            .map(|_| ())
    }
    fn report_descriptor(&self) -> Result<Vec<u8>> {
        Err(Error::backend(
            "Windows exposes parsed HID capabilities; raw descriptor is unavailable",
        ))
    }
}

/// The real overlapped calls against a named pipe of this process, never against a module.
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::time::Instant;
    use windows_sys::Win32::System::Pipes::*;

    fn pipe(name: &str) -> (RawDevice, std::fs::File) {
        let name = format!(r"\\.\pipe\cmh-sdk-test-{}-{name}", std::process::id());
        // SAFETY: a NUL-terminated name; the handle is owned at once.
        let raw = unsafe {
            CreateNamedPipeW(
                wide(&name).as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE,
                1,
                16,
                16,
                0,
                null(),
            )
        };
        assert_ne!(raw, INVALID_HANDLE_VALUE);
        let device = RawDevice {
            handle: Handle(raw),
            input_len: 64,
            output_len: 64,
            feature_len: 32,
        };
        let far_end = std::fs::File::options()
            .read(true)
            .write(true)
            .open(name)
            .unwrap();
        (device, far_end)
    }

    #[test]
    fn a_quiet_module_times_out_and_the_next_report_still_arrives() {
        let (device, mut module) = pipe("quiet");
        let mut buf = [0; 64];
        for _ in 0..20 {
            let read = Transport::read_input(&device, &mut buf, Duration::from_millis(5));
            assert_eq!(read.unwrap(), 0);
        }
        module.write_all(&[1, 2, 3]).unwrap();
        let read = Transport::read_input(&device, &mut buf, Duration::from_secs(5));
        assert_eq!((read.unwrap(), &buf[..3]), (3, &[1, 2, 3][..]));
    }

    #[test]
    fn no_report_is_lost_while_reads_keep_being_cancelled() {
        let (device, mut module) = pipe("race");
        let sender = std::thread::spawn(move || {
            for key in 1..=250u8 {
                module.write_all(&[1, key]).unwrap();
                if key % 5 == 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            module
        });
        let (mut seen, mut buf) = (Vec::new(), [0; 64]);
        let started = Instant::now();
        while seen.len() < 250 && started.elapsed() < Duration::from_secs(20) {
            // Zero: each read is cancelled at once unless a report is there.
            if Transport::read_input(&device, &mut buf, Duration::ZERO).unwrap() > 0 {
                seen.push(buf[1]);
            }
        }
        assert_eq!(seen, (1..=250).collect::<Vec<u8>>());
        drop(sender.join().unwrap());
    }

    #[test]
    fn a_module_that_takes_no_output_gives_an_error_and_works_again_later() {
        let (device, mut module) = pipe("stuck");
        let started = Instant::now();
        let failed = (0..100).find_map(|_| device.write_output(&[2, 1]).err());
        assert!(matches!(failed, Some(Error::Disconnected(_))), "{failed:?}");
        assert!(started.elapsed() < Duration::from_secs(10));
        // The failed command does not end the session.
        let reader = std::thread::spawn(move || {
            let mut sink = [0; 64];
            while module.read(&mut sink).is_ok_and(|n| n > 0) {}
        });
        device.write_output(&[2, 2]).unwrap();
        drop(device);
        reader.join().unwrap();
    }

    #[test]
    fn a_pulled_module_is_an_error_and_not_silence() {
        let (device, module) = pipe("pulled");
        let puller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(module);
        });
        let started = Instant::now();
        let read = Transport::read_input(&device, &mut [0; 64], Duration::from_secs(20));
        assert!(matches!(read, Err(Error::Disconnected(_))), "{read:?}");
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(device.write_output(&[2, 1]).is_err());
        puller.join().unwrap();
    }
}
