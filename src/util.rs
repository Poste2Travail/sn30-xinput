//! Utilitaires : chaînes UTF-16, journal, dossier de données, démarrage automatique.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::*;

pub const APP_NAME: &str = "SN30 XInput";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_KEY: &str = r"Software\Poste2Travail\SN30XInput";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Copie `s` dans un tampon UTF-16 de taille fixe (tronqué, terminé par 0).
pub fn fill_wide(dst: &mut [u16], s: &str) {
    let mut i = 0;
    for c in s.encode_utf16() {
        if i + 1 >= dst.len() {
            break;
        }
        dst[i] = c;
        i += 1;
    }
    dst[i] = 0;
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let d = base.join("SN30XInput");
    let _ = fs::create_dir_all(&d);
    d
}

pub fn log_path() -> PathBuf {
    data_dir().join("sn30-xinput.log")
}

pub fn exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("sn30-xinput.exe"))
}

static LOG: Mutex<Option<File>> = Mutex::new(None);
static mut ECHO: bool = false;

pub fn log_init(echo_console: bool) {
    let p = log_path();
    if fs::metadata(&p).map(|m| m.len() > 1_000_000).unwrap_or(false) {
        let _ = fs::rename(&p, p.with_extension("old.log"));
    }
    let f = OpenOptions::new().create(true).append(true).open(&p).ok();
    *LOG.lock().unwrap() = f;
    unsafe { ECHO = echo_console };
}

fn timestamp() -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (h, m, sec) = ((s / 3600) % 24, (s / 60) % 60, s % 60);
    format!("{h:02}:{m:02}:{sec:02} UTC")
}

pub fn log(msg: &str) {
    let line = format!("[{}] {}\n", timestamp(), msg);
    if let Ok(mut g) = LOG.lock() {
        if let Some(f) = g.as_mut() {
            let _ = f.write_all(line.as_bytes());
            let _ = f.flush();
        }
    }
    if unsafe { ECHO } {
        print!("{line}");
    }
}

#[macro_export]
macro_rules! logf {
    ($($t:tt)*) => { $crate::util::log(&format!($($t)*)) };
}

// ---------- Registre (HKCU) ----------

fn reg_set_sz(root: HKEY, key: &str, name: &str, value: &str) -> bool {
    unsafe {
        let mut h: HKEY = std::ptr::null_mut();
        let k = wide(key);
        if RegCreateKeyExW(root, k.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut h, std::ptr::null_mut())
            != ERROR_SUCCESS
        {
            return false;
        }
        let n = wide(name);
        let v = wide(value);
        let r = RegSetValueExW(h, n.as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32);
        RegCloseKey(h);
        r == ERROR_SUCCESS
    }
}

fn reg_get_sz(root: HKEY, key: &str, name: &str) -> Option<String> {
    unsafe {
        let k = wide(key);
        let n = wide(name);
        let mut buf = vec![0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let r = RegGetValueW(root, k.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut size);
        if r != ERROR_SUCCESS {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

fn reg_delete(root: HKEY, key: &str, name: &str) {
    unsafe {
        let mut h: HKEY = std::ptr::null_mut();
        let k = wide(key);
        if RegOpenKeyExW(root, k.as_ptr(), 0, KEY_SET_VALUE, &mut h) == ERROR_SUCCESS {
            let n = wide(name);
            RegDeleteValueW(h, n.as_ptr());
            RegCloseKey(h);
        }
    }
}

pub fn reg_get_hklm(key: &str, name: &str) -> Option<String> {
    reg_get_sz(HKEY_LOCAL_MACHINE, key, name)
}

pub fn autostart_enabled() -> bool {
    reg_get_sz(HKEY_CURRENT_USER, RUN_KEY, APP_NAME).is_some()
}

pub fn set_autostart(on: bool) -> bool {
    if on {
        reg_set_sz(HKEY_CURRENT_USER, RUN_KEY, APP_NAME, &format!("\"{}\"", exe_path().display()))
    } else {
        reg_delete(HKEY_CURRENT_USER, RUN_KEY, APP_NAME);
        true
    }
}

/// Mémorise le VID/PID de la dernière manette vue (pour « Ne plus masquer » quand elle est éteinte).
pub fn save_last_device(vid: u16, pid: u16) {
    reg_set_sz(HKEY_CURRENT_USER, APP_KEY, "LastDevice", &format!("{vid:04X}:{pid:04X}"));
}

pub fn last_device() -> Option<(u16, u16)> {
    let s = reg_get_sz(HKEY_CURRENT_USER, APP_KEY, "LastDevice")?;
    let (a, b) = s.split_once(':')?;
    Some((u16::from_str_radix(a, 16).ok()?, u16::from_str_radix(b, 16).ok()?))
}

pub fn get_flag(name: &str) -> bool {
    reg_get_sz(HKEY_CURRENT_USER, APP_KEY, name).map(|v| v == "1").unwrap_or(false)
}

pub fn set_flag(name: &str, on: bool) {
    reg_set_sz(HKEY_CURRENT_USER, APP_KEY, name, if on { "1" } else { "0" });
}
