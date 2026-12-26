//! Private, closed report transport. Native HID is supported only on Windows.
use crate::devices::ModuleKind;
use crate::error::Result;
use std::ffi::CString;
use std::time::Duration;

pub(crate) trait Transport: Send {
    fn read_input(&self, buf: &mut [u8], timeout: Duration) -> Result<usize>;
    fn write_output(&self, report: &[u8]) -> Result<()>;
    fn get_feature(&self, buf: &mut [u8]) -> Result<usize>;
    fn send_feature(&self, report: &[u8]) -> Result<()>;
    fn report_descriptor(&self) -> Result<Vec<u8>>;
}

/// A separate handle lets a reader wait while output is in flight.
pub(crate) trait InputReader: Send {
    fn read_input(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HidInterface {
    pub kind: ModuleKind,
    /// Windows interface path; never exposed outside the HAL as identity.
    pub path: CString,
    pub product_id: u16,
    /// Not queried on Windows. The deck falls back to the interface path.
    pub serial: Option<String>,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub release_number: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub interface_number: i32,
    pub port_chain: Option<Vec<u8>>,
    pub usb_bus: Option<String>,
}

/// OS metadata only: no device opens, USB strings or reports.
pub fn enumerate() -> Result<Vec<HidInterface>> {
    scan(&mut new_api()?)
}

pub(crate) struct HidApi;
pub(crate) fn new_api() -> Result<HidApi> {
    Ok(HidApi)
}
pub(crate) fn scan(_api: &mut HidApi) -> Result<Vec<HidInterface>> {
    #[cfg(windows)]
    {
        windows::enumerate()
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::RawDevice;
#[cfg(any(windows, test))]
mod completion;
#[cfg(any(windows, test))]
mod discovery;

#[cfg(not(windows))]
pub(crate) struct RawDevice;
#[cfg(not(windows))]
impl RawDevice {
    pub(crate) fn reader(&self, api: &HidApi, interface: &HidInterface) -> Result<Self> {
        Self::open(api, interface)
    }
    pub(crate) fn open(_api: &HidApi, _interface: &HidInterface) -> Result<Self> {
        Err(crate::Error::backend("native HID is Windows only"))
    }
}
#[cfg(not(windows))]
impl InputReader for RawDevice {
    fn read_input(&mut self, _buf: &mut [u8], _timeout: Duration) -> Result<usize> {
        Err(crate::Error::disconnected("native HID is Windows only"))
    }
}
#[cfg(not(windows))]
impl Transport for RawDevice {
    fn read_input(&self, _buf: &mut [u8], _timeout: Duration) -> Result<usize> {
        Err(crate::Error::disconnected("native HID is Windows only"))
    }
    fn write_output(&self, _report: &[u8]) -> Result<()> {
        Err(crate::Error::disconnected("native HID is Windows only"))
    }
    fn get_feature(&self, _buf: &mut [u8]) -> Result<usize> {
        Err(crate::Error::disconnected("native HID is Windows only"))
    }
    fn send_feature(&self, _report: &[u8]) -> Result<()> {
        Err(crate::Error::disconnected("native HID is Windows only"))
    }
    fn report_descriptor(&self) -> Result<Vec<u8>> {
        Err(crate::Error::backend("native HID is Windows only"))
    }
}
