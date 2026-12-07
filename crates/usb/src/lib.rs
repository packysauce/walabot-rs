//! `walabot-usb` owns device discovery (USB `2c9c:1000`), interface claim, and
//! bulk in/out. It must never parse a phasor or a frame.

/// Vendor ID of the Walabot (per `docs/walabot_usb.inf`).
pub const VID: u16 = 0x2c9c;
/// Product ID of the Walabot.
pub const PID: u16 = 0x1000;

/// A claimed Walabot device. Fields land in M1; the type exists so the workspace
/// agrees on the shape.
#[derive(Debug)]
pub struct Device;

impl Device {
    /// Discover the first Walabot (VID/PID match) on any bus.
    pub fn discover() -> Result<Option<Device>, Error> {
        Ok(None) // no hardware, no fixture: nothing to find yet
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// No backend/libusb available in this build yet.
    NotWired,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotWired => write!(f, "usb backend not wired yet"),
        }
    }
}
