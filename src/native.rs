//! Lecture HID directe de la 8BitDo SN30 Pro for Android / xCloud (VID 2DC8, PID 2101).
//! SDL 2.32 ne connaît pas cette manette : on décode ses rapports nous-mêmes.
//! Disposition des rapports d'après github.com/Volanaro/SN30pro-Xcloud_Windows :
//!   [0] ID de rapport
//!   [1] A=0x01 B=0x02 X=0x08 Y=0x10 LB=0x40 RB=0x80
//!   [2] L2=0x01 R2=0x02 Select=0x04 Start=0x08 Home=0x10 L3=0x20 R3=0x40
//!   [3] croix (hat 0..7, 8/15 = relâchée)
//!   [4..6] stick gauche X, [6..8] Y   (u16 little-endian, centre 0x8000)
//!   [8..10] stick droit X, [10..12] Y
//!   [12] gâchette droite, [13] gâchette gauche (0..255)

use std::sync::{Arc, Mutex};

use vigem_client::{XButtons, XGamepad};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;

use crate::logf;

pub const VID: u16 = 0x2DC8;
pub const PID: u16 = 0x2101;

pub fn is_native(vid: u16, pid: u16) -> bool {
    vid == VID && pid == PID
}

/// Décode un rapport brut en état de manette Xbox 360.
pub fn parse(r: &[u8], swap_ab: bool) -> Option<XGamepad> {
    if r.len() < 14 {
        return None;
    }
    let (b1, b2) = (r[1], r[2]);
    let mut raw = 0u16;
    let mut set = |cond: bool, bit: u16| {
        if cond {
            raw |= bit
        }
    };
    let (a, b, x, y) = if swap_ab {
        (b1 & 0x02, b1 & 0x01, b1 & 0x10, b1 & 0x08)
    } else {
        (b1 & 0x01, b1 & 0x02, b1 & 0x08, b1 & 0x10)
    };
    set(a != 0, XButtons::A);
    set(b != 0, XButtons::B);
    set(x != 0, XButtons::X);
    set(y != 0, XButtons::Y);
    set(b1 & 0x40 != 0, XButtons::LB);
    set(b1 & 0x80 != 0, XButtons::RB);
    set(b2 & 0x04 != 0, XButtons::BACK);
    set(b2 & 0x08 != 0, XButtons::START);
    set(b2 & 0x10 != 0, XButtons::GUIDE);
    set(b2 & 0x20 != 0, XButtons::LTHUMB);
    set(b2 & 0x40 != 0, XButtons::RTHUMB);
    // Croix, diagonales comprises
    let (up, right, down, left) = match r[3] {
        0 => (true, false, false, false),
        1 => (true, true, false, false),
        2 => (false, true, false, false),
        3 => (false, true, true, false),
        4 => (false, false, true, false),
        5 => (false, false, true, true),
        6 => (false, false, false, true),
        7 => (true, false, false, true),
        _ => (false, false, false, false),
    };
    set(up, XButtons::UP);
    set(right, XButtons::RIGHT);
    set(down, XButtons::DOWN);
    set(left, XButtons::LEFT);

    let axis = |i: usize| (u16::from_le_bytes([r[i], r[i + 1]]) as i32 - 32768) as i16;
    let inv = |v: i16| if v == i16::MIN { i16::MAX } else { -v };
    // Gâchettes : valeur analogique, ou bouton numérique L2/R2 si l'analogique vaut 0
    let lt = if r[13] == 0 && b2 & 0x01 != 0 { 255 } else { r[13] };
    let rt = if r[12] == 0 && b2 & 0x02 != 0 { 255 } else { r[12] };

    Some(XGamepad {
        buttons: XButtons { raw },
        left_trigger: lt,
        right_trigger: rt,
        thumb_lx: axis(4),
        thumb_ly: inv(axis(6)),
        thumb_rx: axis(8),
        thumb_ry: inv(axis(10)),
    })
}

#[derive(Default)]
pub struct Shared {
    pub report: Vec<u8>,
    pub seq: u64,
    pub alive: bool,
}

pub struct NativePad {
    pub shared: Arc<Mutex<Shared>>,
    pub last_seq: u64,
}

impl NativePad {
    pub fn alive(&self) -> bool {
        self.shared.lock().map(|s| s.alive).unwrap_or(false)
    }
    /// Dernier rapport reçu, s'il est nouveau.
    pub fn take_new(&mut self) -> Option<Vec<u8>> {
        let s = self.shared.lock().ok()?;
        if s.seq != self.last_seq {
            self.last_seq = s.seq;
            Some(s.report.clone())
        } else {
            None
        }
    }
}

fn wide_ptr_to_string(p: *const u16) -> String {
    let mut n = 0;
    unsafe {
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

/// Chemins d'interface de tous les périphériques HID présents.
fn hid_paths() -> Vec<Vec<u16>> {
    let mut out = Vec::new();
    unsafe {
        let mut guid = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set == -1isize as HDEVINFO {
            return out;
        }
        let mut i = 0;
        loop {
            let mut ifd: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            ifd.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, i, &mut ifd) == 0 {
                break;
            }
            i += 1;
            let mut needed = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &ifd, std::ptr::null_mut(), 0, &mut needed, std::ptr::null_mut());
            if needed == 0 {
                continue;
            }
            let mut buf = vec![0u64; (needed as usize + 7) / 8];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &ifd, detail, needed, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                continue;
            }
            let path = wide_ptr_to_string((*detail).DevicePath.as_ptr());
            out.push(path.encode_utf16().chain(std::iter::once(0)).collect());
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}

unsafe fn open(path: &[u16], access: u32) -> HANDLE {
    CreateFileW(path.as_ptr(), access, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
}

/// Cherche la manette et démarre un thread de lecture. Retourne None si absente.
pub fn connect() -> Option<NativePad> {
    for path in hid_paths() {
        unsafe {
            let probe = open(&path, 0);
            if probe == INVALID_HANDLE_VALUE {
                continue;
            }
            let mut attr: HIDD_ATTRIBUTES = std::mem::zeroed();
            attr.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
            let ok = HidD_GetAttributes(probe, &mut attr) != 0 && is_native(attr.VendorID, attr.ProductID);
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            let mut good = false;
            if ok {
                let mut pp: PHIDP_PREPARSED_DATA = 0;
                if HidD_GetPreparsedData(probe, &mut pp) != 0 {
                    good = HidP_GetCaps(pp, &mut caps) == HIDP_STATUS_SUCCESS
                        && caps.UsagePage == 0x01
                        && (caps.Usage == 0x05 || caps.Usage == 0x04)
                        && caps.InputReportByteLength >= 14;
                    HidD_FreePreparsedData(pp);
                }
            }
            CloseHandle(probe);
            if !good {
                continue;
            }
            let mut h = open(&path, GENERIC_READ | GENERIC_WRITE);
            if h == INVALID_HANDLE_VALUE {
                h = open(&path, GENERIC_READ);
            }
            if h == INVALID_HANDLE_VALUE {
                logf!("SN30 trouvée mais ouverture refusée (erreur {})", GetLastError());
                continue;
            }
            let len = caps.InputReportByteLength as usize;
            logf!("SN30 Pro (2DC8:2101) ouverte en HID direct, rapports de {len} octets");
            let shared = Arc::new(Mutex::new(Shared { alive: true, ..Default::default() }));
            let sh = shared.clone();
            let hv = h as isize;
            std::thread::spawn(move || {
                let h = hv as HANDLE;
                let mut buf = vec![0u8; len];
                loop {
                    let mut read = 0u32;
                    let ok = ReadFile(h, buf.as_mut_ptr(), len as u32, &mut read, std::ptr::null_mut());
                    if ok == 0 {
                        logf!("Lecture HID interrompue (erreur {})", GetLastError());
                        break;
                    }
                    if let Ok(mut s) = sh.lock() {
                        s.report.clear();
                        s.report.extend_from_slice(&buf[..read as usize]);
                        s.seq += 1;
                    }
                }
                if let Ok(mut s) = sh.lock() {
                    s.alive = false;
                }
                CloseHandle(h);
            });
            return Some(NativePad { shared, last_seq: 0 });
        }
    }
    None
}
