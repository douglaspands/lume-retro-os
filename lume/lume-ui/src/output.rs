//! The colours of the display output (launcher-adjustments D14): the `CTM` and `GAMMA_LUT`
//! properties of the CRTC, registers of the display chip. They are written when the launcher
//! starts and when the choice changes, never per frame, and stay on the CRTC whoever draws next:
//! the games, their menus and the notices have the same colours with no work of the CPU or GPU.
//!
//! Only the DRM master may write. While the launcher is on the screen that is SDL's own file, so
//! nothing is opened here. No libdrm: the kernel's uapi, as in lume-menu.

use std::io;
use std::os::fd::RawFd;

use lume_core::colors::{lut_entry, s31_32, Plan, Support};

const fn ioc(dir: u32, nr: u32, size: usize) -> libc::c_ulong {
    ((dir << 30) | ((size as u32) << 16) | ((b'd' as u32) << 8) | nr) as libc::c_ulong
}
const RW: u32 = 3;
const OBJECT_CRTC: u32 = 0xcccc_cccc;

#[repr(C)]
#[derive(Default)]
struct CardRes {
    fbs: u64,
    crtcs: u64,
    connectors: u64,
    encoders: u64,
    counts: [u32; 4],
    sizes: [u32; 4],
}

#[repr(C)]
#[derive(Default)]
struct GetCrtc {
    connectors: u64,
    count_connectors: u32,
    crtc_id: u32,
    fb_id: u32,
    at: [u32; 2],
    gamma_size: u32,
    mode_valid: u32,
    mode: [u32; 17],
}

#[repr(C)]
#[derive(Default)]
struct GetProperty {
    values: u64,
    enums: u64,
    prop_id: u32,
    flags: u32,
    name: [u8; 32],
    count_values: u32,
    count_enums: u32,
}

#[repr(C)]
#[derive(Default)]
struct ObjProperties {
    props: u64,
    values: u64,
    count: u32,
    obj_id: u32,
    obj_type: u32,
}

#[repr(C)]
struct ObjSetProperty {
    value: u64,
    prop_id: u32,
    obj_id: u32,
    obj_type: u32,
}

#[repr(C)]
struct CreateBlob {
    data: u64,
    length: u32,
    blob_id: u32,
}

const GET_RESOURCES: libc::c_ulong = ioc(RW, 0xa0, size_of::<CardRes>());
const GET_CRTC: libc::c_ulong = ioc(RW, 0xa1, size_of::<GetCrtc>());
const GET_PROPERTY: libc::c_ulong = ioc(RW, 0xaa, size_of::<GetProperty>());
const OBJ_GET_PROPERTIES: libc::c_ulong = ioc(RW, 0xb9, size_of::<ObjProperties>());
const OBJ_SET_PROPERTY: libc::c_ulong = ioc(RW, 0xba, size_of::<ObjSetProperty>());
const CREATE_BLOB: libc::c_ulong = ioc(RW, 0xbd, size_of::<CreateBlob>());
const DESTROY_BLOB: libc::c_ulong = ioc(RW, 0xbe, size_of::<u32>());

fn ioctl<T>(fd: RawFd, req: libc::c_ulong, arg: &mut T) -> io::Result<()> {
    loop {
        // SAFETY: each request above carries the size of the struct it is called with
        if unsafe { libc::ioctl(fd, req as _, arg as *mut T) } == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// A colour property of the CRTC and the blob it has now (0: none).
#[derive(Debug, Clone, Copy, Default)]
struct Prop {
    id: u32,
    now: u64,
}

/// The CRTC of the launcher and what it can do.
#[derive(Debug, Clone, Copy)]
pub struct Output {
    fd: RawFd,
    crtc: u32,
    ctm: Prop,
    lut: Prop,
    lut_size: usize,
}

impl Output {
    /// The output SDL shows the launcher on, through SDL's own file; None without one, or with a
    /// kernel that has no colours for it.
    pub fn find() -> Option<Output> {
        std::fs::read_dir("/proc/self/fd").ok()?.flatten().find_map(|f| {
            let fd: RawFd = f.file_name().to_str()?.parse().ok()?;
            let card = std::fs::read_link(f.path()).is_ok_and(|p| p.to_string_lossy().starts_with("/dev/dri/card"));
            card.then(|| Output::on(fd))?
        })
    }

    fn on(fd: RawFd) -> Option<Output> {
        let mut crtcs = [0u32; 8];
        let mut res = CardRes { crtcs: crtcs.as_mut_ptr() as u64, counts: [0, 8, 0, 0], ..Default::default() };
        ioctl(fd, GET_RESOURCES, &mut res).ok()?;
        let n = (res.counts[1] as usize).min(crtcs.len());
        let crtc = crtcs[..n].iter().copied().find(|id| {
            let mut c = GetCrtc { crtc_id: *id, ..Default::default() };
            ioctl(fd, GET_CRTC, &mut c).is_ok() && c.mode_valid != 0
        })?;
        let mut o = Output { fd, crtc, ctm: Prop::default(), lut: Prop::default(), lut_size: 0 };
        o.read()?;
        (o.ctm.id != 0).then_some(o)
    }

    /// The colour properties and their values now.
    fn read(&mut self) -> Option<()> {
        let (mut ids, mut values) = ([0u32; 64], [0u64; 64]);
        let mut p = ObjProperties {
            props: ids.as_mut_ptr() as u64,
            values: values.as_mut_ptr() as u64,
            count: ids.len() as u32,
            obj_id: self.crtc,
            obj_type: OBJECT_CRTC,
        };
        ioctl(self.fd, OBJ_GET_PROPERTIES, &mut p).ok()?;
        for (id, now) in ids.into_iter().zip(values).take(p.count as usize) {
            let mut g = GetProperty { prop_id: id, ..Default::default() };
            if ioctl(self.fd, GET_PROPERTY, &mut g).is_err() {
                continue;
            }
            match g.name.split(|b| *b == 0).next() {
                Some(b"CTM") => self.ctm = Prop { id, now },
                Some(b"GAMMA_LUT") => self.lut = Prop { id, now },
                Some(b"GAMMA_LUT_SIZE") => self.lut_size = now as usize,
                _ => {}
            }
        }
        Some(())
    }

    fn has_lut(&self) -> bool {
        self.lut.id != 0 && (2..=4096).contains(&self.lut_size)
    }

    pub fn support(&self) -> Support {
        Support { contrast: self.has_lut() }
    }

    /// Puts `plan` on the output. A block that is off and stays off is not written.
    pub fn apply(&mut self, plan: &Plan) -> io::Result<()> {
        self.read().ok_or_else(io::Error::last_os_error)?;
        let ctm = plan.ctm.map(|m| m.iter().flat_map(|v| s31_32(*v).to_ne_bytes()).collect::<Vec<u8>>());
        self.set(self.ctm, ctm)?;
        if self.has_lut() {
            let size = self.lut_size;
            let lut = plan.lut.map(|l| {
                (0..size).flat_map(|i| [lut_entry(l[0], i, size), lut_entry(l[1], i, size), lut_entry(l[2], i, size), 0]).flat_map(u16::to_ne_bytes).collect()
            });
            self.set(self.lut, lut)?;
        }
        Ok(())
    }

    fn set(&self, prop: Prop, data: Option<Vec<u8>>) -> io::Result<()> {
        let mut blob = CreateBlob { data: 0, length: 0, blob_id: 0 };
        match &data {
            Some(d) => {
                (blob.data, blob.length) = (d.as_ptr() as u64, d.len() as u32);
                ioctl(self.fd, CREATE_BLOB, &mut blob)?;
            }
            None if prop.now == 0 => return Ok(()),
            None => {}
        }
        let mut s = ObjSetProperty { value: blob.blob_id as u64, prop_id: prop.id, obj_id: self.crtc, obj_type: OBJECT_CRTC };
        // a frame on its way to the screen answers EBUSY for one refresh at most
        let mut r = ioctl(self.fd, OBJ_SET_PROPERTY, &mut s);
        for _ in 0..5 {
            if !matches!(&r, Err(e) if e.raw_os_error() == Some(libc::EBUSY)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            r = ioctl(self.fd, OBJ_SET_PROPERTY, &mut s);
        }
        if data.is_some() {
            // the CRTC keeps its own reference
            let _ = ioctl(self.fd, DESTROY_BLOB, &mut blob.blob_id);
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_structs_have_the_sizes_of_the_kernel() {
        // include/uapi/drm/drm_mode.h, the same on 32 and 64 bits
        assert_eq!((size_of::<CardRes>(), size_of::<GetCrtc>(), size_of::<GetProperty>()), (64, 104, 64));
        assert_eq!((size_of::<ObjProperties>(), size_of::<ObjSetProperty>(), size_of::<CreateBlob>()), (32, 24, 16));
    }
}
