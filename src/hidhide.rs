//! Intégration HidHide : masque la vraie manette aux jeux, sauf pour ce programme.
//! Toutes les opérations passent par HidHideCLI.exe et exigent les droits administrateur.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;

use crate::logf;
use crate::util::{exe_path, reg_get_hklm, wide};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn find_cli() -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for key in [
        r"SOFTWARE\Nefarius Software Solutions e.U.\Nefarius Software Solutions e.U. HidHide",
        r"SOFTWARE\WOW6432Node\Nefarius Software Solutions e.U.\Nefarius Software Solutions e.U. HidHide",
    ] {
        if let Some(p) = reg_get_hklm(key, "Path") {
            roots.push(PathBuf::from(p));
        }
    }
    for var in ["ProgramW6432", "ProgramFiles"] {
        if let Some(pf) = std::env::var_os(var) {
            roots.push(PathBuf::from(pf).join("Nefarius Software Solutions").join("HidHide"));
        }
    }
    for r in &roots {
        for c in [r.join("x64").join("HidHideCLI.exe"), r.join("HidHideCLI.exe")] {
            if c.is_file() {
                return Some(c);
            }
        }
        if let Some(found) = search(r, 3) {
            return Some(found);
        }
    }
    None
}

fn search(dir: &Path, depth: u32) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() && p.file_name().map(|n| n.eq_ignore_ascii_case("HidHideCLI.exe")).unwrap_or(false) {
            return Some(p);
        }
        if p.is_dir() && depth > 0 {
            if let Some(f) = search(&p, depth - 1) {
                return Some(f);
            }
        }
    }
    None
}

fn run(cli: &Path, args: &[&str]) -> bool {
    match Command::new(cli).args(args).creation_flags(CREATE_NO_WINDOW).output() {
        Ok(o) => {
            logf!("HidHideCLI {:?} -> {} {}", args, o.status, String::from_utf8_lossy(&o.stdout).trim());
            o.status.success()
        }
        Err(e) => {
            logf!("HidHideCLI {:?} impossible : {e}", args);
            false
        }
    }
}

/// Identifiants d'instance des périphériques HID présents correspondant au VID/PID.
/// Gère l'USB (VID_xxxx&PID_yyyy) et le Bluetooth (..._VID&0002xxxx_PID&yyyy).
pub fn device_instances(vid: u16, pid: u16, present_only: bool) -> Vec<String> {
    let mut out = Vec::new();
    let v = format!("{vid:04X}");
    let p = format!("{pid:04X}");
    unsafe {
        let enumerator = wide("HID");
        let set = SetupDiGetClassDevsW(std::ptr::null(), enumerator.as_ptr(), std::ptr::null_mut(), if present_only { DIGCF_ALLCLASSES | DIGCF_PRESENT } else { DIGCF_ALLCLASSES });
        if set == -1isize as HDEVINFO {
            return out;
        }
        let mut i = 0u32;
        loop {
            let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(set, i, &mut info) == 0 {
                break;
            }
            i += 1;
            let mut buf = [0u16; 512];
            let mut needed = 0u32;
            if SetupDiGetDeviceInstanceIdW(set, &info, buf.as_mut_ptr(), buf.len() as u32, &mut needed) == 0 {
                continue;
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
            let id = String::from_utf16_lossy(&buf[..len]);
            let up = id.to_uppercase();
            let vid_ok = up.contains(&format!("VID_{v}")) || up.contains(&format!("VID&0001{v}")) || up.contains(&format!("VID&0002{v}"));
            let pid_ok = up.contains(&format!("PID_{p}")) || up.contains(&format!("PID&{p}"));
            if vid_ok && pid_ok {
                out.push(id);
            }
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// Codes de sortie du mode élevé.
pub const EXIT_OK: i32 = 0;
pub const EXIT_NO_CLI: i32 = 2;
pub const EXIT_NO_DEVICE: i32 = 3;
pub const EXIT_FAIL: i32 = 4;

/// Autorise ce programme à voir les périphériques masqués (installateur).
pub fn register_app() -> i32 {
    let Some(cli) = find_cli() else { return EXIT_NO_CLI };
    let exe = exe_path();
    if run(&cli, &["--app-reg", &exe.to_string_lossy()]) { EXIT_OK } else { EXIT_FAIL }
}

pub fn unregister_app() -> i32 {
    let Some(cli) = find_cli() else { return EXIT_NO_CLI };
    let exe = exe_path();
    if run(&cli, &["--app-unreg", &exe.to_string_lossy()]) { EXIT_OK } else { EXIT_FAIL }
}

pub fn hide(vid: u16, pid: u16) -> i32 {
    let Some(cli) = find_cli() else { return EXIT_NO_CLI };
    let ids = device_instances(vid, pid, true);
    if ids.is_empty() {
        return EXIT_NO_DEVICE;
    }
    let exe = exe_path();
    let mut ok = run(&cli, &["--app-reg", &exe.to_string_lossy()]);
    for id in &ids {
        ok &= run(&cli, &["--dev-hide", id]);
    }
    ok &= run(&cli, &["--cloak-on"]);
    if ok { EXIT_OK } else { EXIT_FAIL }
}

pub fn unhide(vid: u16, pid: u16) -> i32 {
    let Some(cli) = find_cli() else { return EXIT_NO_CLI };
    let ids = device_instances(vid, pid, false);
    if ids.is_empty() {
        return EXIT_NO_DEVICE;
    }
    let mut ok = true;
    for id in &ids {
        ok &= run(&cli, &["--dev-unhide", id]);
    }
    if ok { EXIT_OK } else { EXIT_FAIL }
}
