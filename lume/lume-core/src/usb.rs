//! Reader of the console's address on the USB cable, `/run/lume/usb/address` (docs/SERVICOS.md,
//! section 5.2): one IPv4 address and an end of line, written by `usb-gadget` when the gadget
//! starts (the `.1` of the console's /30, from its serial number; docs/LUME-LINK.md).
//!
//! Today the file is never removed when the gadget stops, so it can name an address of a gadget
//! that is down. The decision of 2026-12-21 (docs/SERVICOS.md, section 20, item 4) moves it to
//! `usb/state` with the gadget's `pid` in the migration of lume-integration 3.1; this reader is
//! where that change lands for the Rust side.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

/// `$LUME_RUN/usb/address` (default `/run/lume/usb/address`).
pub fn address_path() -> PathBuf {
    crate::paths::USB_ADDRESS.path()
}

/// The address of the file's text: one IPv4 address (spaces and the end of line around it
/// ignored); None for anything else.
pub fn parse_address(text: &str) -> Option<Ipv4Addr> {
    text.trim().parse().ok()
}

/// The address in the file at `path`; None without the file (the USB service never started, or
/// no USB controller) or with a broken one.
pub fn read_address(path: &Path) -> Option<Ipv4Addr> {
    parse_address(&std::fs::read_to_string(path).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_of_the_gadget() {
        // what usb-gadget writes (cmd_start, docs/SERVICOS.md 5.2)
        assert_eq!(parse_address("10.55.8.213\n"), Some(Ipv4Addr::new(10, 55, 8, 213)));
        for bad in ["", "\n", "10.55.8\n", "10.55.8.213 10.55.8.214\n", "host\n"] {
            assert_eq!(parse_address(bad), None, "{bad:?}");
        }
        let d = crate::testdir::TestDir::create("lume-usb");
        assert_eq!(read_address(&d.join("address")), None);
        std::fs::write(d.join("address"), "10.55.237.17\n").unwrap();
        assert_eq!(read_address(&d.join("address")).map(|a| a.to_string()).as_deref(), Some("10.55.237.17"));
        assert!(address_path().ends_with("usb/address"));
    }
}
