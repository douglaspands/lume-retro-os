//! Client of the state of `usb-gadget`, `/run/lume/usb/state` (lume-integration 3.1;
//! docs/SERVICOS.md, sections 5.2 and 19): the contract's `key value` lines ([`crate::contract`]),
//! written whole by the shell service (`usb_state` in aports/lume-usb/.../usb-gadget) when the
//! gadget starts and when the host role of a USB-C to USB-C cable changes, and removed when the
//! service stops, so a reader never sees the address of a gadget that is down.
//!
//! ```text
//! version 1
//! address 10.55.26.141                    the console's address on the cable: the .1 of its /30,
//!                                         from its serial number (docs/LUME-LINK.md)
//! host on usb1 10.55.0.202 10.55.0.201    console-host: waiting | on <if> <own> <other> |
//!                                         off <why> | refused <why> (only once it was on)
//! pid 4242                                the run loop of usb-gadget
//! ```
//!
//! Both sides test the same sample, `lume-core/samples/usb-state`: this module's tests read it,
//! and tests/usb/test_usb_gadget.sh compares what the shell writes with it.
//! (Until 3.1 the address was the file `usb/address`, never removed; `usb/console-host` and the
//! command `usb-gadget console-host on|off` are gone, decisions 3 and 4 of section 20.)

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::contract::{Reader, Service, State, Unavailable};

/// The service's folder name under `/run/lume`.
pub const NAME: &str = "usb";
/// The state versions this side reads; `usb-gadget` writes the last (`USB_STATE_VERSION`).
pub const VERSIONS: &[u32] = &[1];

/// `usb-gadget` as a service of the contract: `$LUME_RUN/usb` (default `/run/lume/usb`).
pub fn service() -> Service {
    Service::at(NAME, crate::paths::USB.path(), VERSIONS)
}

/// `$LUME_RUN/usb/state`.
pub fn state_path() -> PathBuf {
    service().state_path()
}

/// What the state says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsbState {
    /// the console's address on the cable; None before the gadget is built (no USB controller)
    pub address: Option<Ipv4Addr>,
    /// the status of the host role of a C-C cable, as written (`on usb1 ...`); None when it was
    /// never on since the service started
    pub host: Option<String>,
}

impl UsbState {
    /// The fields of a state the reader took (an address that is not one IPv4 address is None).
    pub fn from_state(s: &State) -> UsbState {
        UsbState { address: s.get("address").and_then(|a| a.parse().ok()), host: s.get("host").map(str::to_string) }
    }

    /// This console's address on the link to another console: its end of the host role's network
    /// while that role is on, else its own as a device.
    pub fn link_address(&self) -> Option<Ipv4Addr> {
        let mut host = self.host.as_deref().unwrap_or("").split_whitespace();
        match (host.next(), host.nth(1)) {
            (Some("on"), Some(own)) => own.parse().ok(),
            _ => self.address,
        }
    }

    /// The state as the shell writes it (the tests of both sides, and a fake service).
    pub fn to_state(&self, pid: u32) -> State {
        let mut s = State::new(VERSIONS[VERSIONS.len() - 1]);
        if let Some(a) = self.address {
            s.push("address", a.to_string());
        }
        if let Some(h) = &self.host {
            s.push("host", h.clone());
        }
        s.with(crate::contract::PID_KEY, pid.to_string())
    }
}

/// The kernel's USB role switches (LUME_USB_ROLE_CLASS replaces the folder in the tests).
pub fn role_class() -> PathBuf {
    std::env::var_os("LUME_USB_ROLE_CLASS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/sys/class/usb_role"))
}

/// This console gives the cable VBUS (the R36S: a USB role switch in `class`); the GA36 does
/// not (P-54).
pub fn powers_cable(class: &Path) -> bool {
    std::fs::read_dir(class).is_ok_and(|mut d| d.next().is_some())
}

/// One reader for the process: an unknown version is logged once, however often the launcher
/// draws the line that shows the address.
static READER: Mutex<Option<Reader>> = Mutex::new(None);

/// The state in the file at `path` (the service's `state`, or a test's): not running without
/// the file or when the run loop that wrote it is gone, unavailable with another version.
pub fn read_at(path: &Path) -> Result<UsbState, Unavailable> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Unavailable::NotRunning),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => return Err(Unavailable::Malformed("utf-8")),
        Err(e) => return Err(Unavailable::Io(e.kind())),
    };
    let mut reader = READER.lock().unwrap_or_else(|e| e.into_inner());
    reader.get_or_insert_with(|| service().reader("lume-core")).parse(&text).map(|s| UsbState::from_state(&s))
}

/// The state now ([`state_path`]).
pub fn read() -> Result<UsbState, Unavailable> {
    read_at(&state_path())
}

/// The console's address on the cable in the state at `path`; None while the USB service does
/// not run (or before the gadget is built, or with a state this build does not read).
pub fn read_address(path: &Path) -> Option<Ipv4Addr> {
    read_at(path).ok()?.address
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sample both sides test (tests/usb/test_usb_gadget.sh compares the shell's state with it).
    const SAMPLE: &str = include_str!("../samples/usb-state");

    fn with_pid(text: &str, pid: u32) -> String {
        text.replace("pid 4242\n", &format!("pid {pid}\n"))
    }

    #[test]
    fn the_sample_of_the_shell_is_read() {
        let s = State::parse(SAMPLE).unwrap();
        assert_eq!(s.version, 1);
        let u = UsbState::from_state(&s);
        assert_eq!(u.address, Some(Ipv4Addr::new(10, 55, 26, 141)));
        assert_eq!(u.host.as_deref(), Some("on usb1 10.55.0.202 10.55.0.201"));
        // the writer's side: the same bytes, key for key and in order
        assert_eq!(u.to_state(4242).format().unwrap(), SAMPLE);
        // the lines the shell writes before console-host was ever on, and without a controller
        let plain = UsbState { host: None, ..u.clone() };
        // the address of the link: the host role's own, else the device's
        assert_eq!(u.link_address(), Some(Ipv4Addr::new(10, 55, 0, 202)));
        assert_eq!(plain.link_address(), u.address);
        assert_eq!(UsbState { host: Some("waiting".into()), ..u.clone() }.link_address(), u.address);
        assert_eq!(plain.to_state(7).format().unwrap(), "version 1\naddress 10.55.26.141\npid 7\n");
        assert_eq!(UsbState::default().to_state(7).format().unwrap(), "version 1\npid 7\n");
        // every status console-host writes is a value of the contract
        for host in ["waiting", "off no Lume console within 20 s", "refused the port is in use (UDC configured, VBUS unknown): never the host while a PC or another console powers the cable"] {
            assert!(UsbState { host: Some(host.into()), ..u.clone() }.to_state(7).format().is_ok(), "{host}");
        }
    }

    #[test]
    fn the_address_is_there_only_while_the_service_runs() {
        let d = crate::testdir::TestDir::create("lume-usb");
        let path = d.join("state");
        assert_eq!(read_at(&path), Err(Unavailable::NotRunning));
        assert_eq!(read_address(&path), None);
        // the run loop lives: its address
        std::fs::write(&path, with_pid(SAMPLE, std::process::id())).unwrap();
        assert_eq!(read_address(&path).map(|a| a.to_string()).as_deref(), Some("10.55.26.141"));
        assert_eq!(read_at(&path).unwrap().host.as_deref(), Some("on usb1 10.55.0.202 10.55.0.201"));
        // a state left by a run loop that died: no address (the file `address` of before 3.1
        // stayed after the service stopped)
        let mut dead = std::process::Command::new("/bin/true").spawn().unwrap();
        let pid = dead.id();
        dead.wait().unwrap();
        std::fs::write(&path, with_pid(SAMPLE, pid)).unwrap();
        assert_eq!(read_at(&path), Err(Unavailable::NotRunning));
        // a version this build does not know, a cut file, the old one-line file: no address
        std::fs::write(&path, format!("version 2\naddress 10.55.26.141\npid {}\n", std::process::id())).unwrap();
        assert_eq!(read_at(&path), Err(Unavailable::Version(2)));
        std::fs::write(&path, "version 1\naddress 10.55.26.141").unwrap();
        assert_eq!(read_at(&path), Err(Unavailable::Cut));
        std::fs::write(&path, "10.55.26.141\n").unwrap();
        assert_eq!(read_address(&path), None);
        // a broken address is no address, the rest of the state still reads
        std::fs::write(&path, format!("version 1\naddress host\npid {}\n", std::process::id())).unwrap();
        assert_eq!(read_at(&path), Ok(UsbState::default()));
        assert!(state_path().ends_with("usb/state"));
        assert_eq!(service().dir, crate::paths::USB.path());
    }
}
