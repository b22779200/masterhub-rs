//! The real modules, through [`cmh-sdk`](https://github.com/infinitygp/cmh-sdk).
//!
//! This is the only crate that knows the SDK. The rest of the project sees
//! [`HidTransport`](hub_hal::HidTransport), so the SDK can be replaced here.
//!
//! One thread owns every open module. It switches the key panel and the dial to software control
//! when they appear, because they send no input before that, and back when it ends. While the
//! official software runs it opens nothing and closes what is open.
//!
//! Windows only: elsewhere the SDK would need a C library of the system.
#![cfg(windows)]

mod transport;
mod worker;

pub use transport::{CmhTransport, DeviceStatus, Options, RawReport, Released};

#[cfg(feature = "simulator")]
pub use cmh_sdk::{
    simulator::{SimulatedModule, Simulator},
    ModuleKind,
};
