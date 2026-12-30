//! USB HID transport and hot-plug hub for the MasterHUB modules.
//!
//! ```no_run
//! use mh_device::{Event, Hub};
//! use mh_protocol::ModuleKind;
//!
//! let hub = Hub::start()?;
//! for event in hub.events().iter() {
//!     match event {
//!         Event::Connected(id) if id.kind == ModuleKind::Keys => { /* draw the keys */ }
//!         Event::KeyDown { index, .. } => println!("key {index} down"),
//!         _ => {}
//!     }
//! }
//! # Ok::<(), mh_device::Error>(())
//! ```

mod events;
mod hub;
#[cfg(windows)]
mod listed;
pub mod location;
mod module;
mod notify;
#[cfg(windows)]
mod overlapped;
/// Public for `examples/pipeline_mac.rs`; HubDeck uses it through [`Module::send_all`].
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub mod pictures;
pub mod recover;
mod steady;

pub use events::{Event, ModuleId};
pub use hub::Hub;
pub use module::Module;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HID error: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("module {0} is not connected")]
    NotConnected(String),
    #[error("refusing a forbidden report (firmware, serial number or factory command)")]
    Forbidden,
    #[error("{kind} {serial} did not answer after switching to software mode; pull it off the base and put it back")]
    NoAnswer { kind: &'static str, serial: String },
    #[error("{0} is in hardware mode; reading it now would wedge its firmware")]
    HardwareMode(&'static str),
    #[error("{0} does not support this request")]
    Unsupported(&'static str),
    #[error("{0}")]
    Write(String),
}

impl Error {
    /// The kind of failure in a few plain letters, for the usage report: the system's error number (`os433`),
    /// `timeout`, `iokite00002ed`; never the text, which can hold a path or a serial number.
    pub fn code(&self) -> String {
        match self {
            Self::Hid(hidapi::HidError::IoError { error }) => error.raw_os_error().map_or_else(|| "io".into(), |n| format!("os{n}")),
            Self::Hid(_) => "hid".into(),
            Self::NotConnected(_) => "gone".into(),
            Self::Forbidden => "forbidden".into(),
            Self::NoAnswer { .. } => "noanswer".into(),
            Self::HardwareMode(_) => "hardware".into(),
            Self::Unsupported(_) => "unsupported".into(),
            Self::Write(text) => write_code(text),
        }
    }
}

/// The code in the words of [`Error::Write`] (`overlapped.rs`, `pictures.rs`).
fn write_code(text: &str) -> String {
    let after = |mark: &str| text.split_once(mark).map(|(_, n)| n.chars().take_while(char::is_ascii_alphanumeric).take(10).collect::<String>()).filter(|n| !n.is_empty());
    if text.contains("did not end") {
        "timeout".into()
    } else if let Some(n) = after("Windows error ") {
        format!("os{n}")
    } else if let Some(n) = after("IOKit 0x") {
        format!("iokit{n}")
    } else {
        "write".into()
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_s_code_is_plain_and_holds_no_text() {
        assert_eq!(Error::Write("write failed: Windows error 433".into()).code(), "os433");
        assert_eq!(Error::Write("a write did not end in 1000 ms".into()).code(), "timeout");
        assert_eq!(Error::Write("write failed: IOKit 0xe00002ed".into()).code(), "iokite00002ed");
        assert_eq!(Error::Write("a report of 70 B, longer than the report length 64".into()).code(), "write");
        assert_eq!(Error::Hid(std::io::Error::from_raw_os_error(1167).into()).code(), "os1167");
        assert_eq!(Error::NotConnected("keys MH0123456789".into()).code(), "gone");
    }
}
