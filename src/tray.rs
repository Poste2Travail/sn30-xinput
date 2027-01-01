//! Icône de zone de notification + menu contextuel (Win32 pur).

use std::cell::RefCell;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::util::{fill_wide, wide, APP_NAME};

pub const WM_TRAY: u32 = WM_APP + 1;
pub const WM_ELEVATED_DONE: u32 = WM_APP + 2;

const ID_STATUS: usize = 100;
const ID_HIDE: usize = 101;
const ID_UNHIDE: usize = 102;
const ID_AUTOSTART: usize = 103;
const ID_LOGS: usize = 104;
const ID_QUIT: usize = 105;
const ID_SWAP_AB: usize = 106;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Hide,
    Unhide,
    ToggleAutostart,
    ToggleSwapAB,
    OpenLogs,
    Quit,
    /// Résultat d'une opération élevée : (opération, code de sortie)
    ElevatedDone(u32, i32),
}

pub struct MenuState {
    pub status: String,
    pub autostart: bool,
    pub swap_ab: bool,
}

thread_local! {
    static ACTIONS: RefCell<Vec<Action>> = RefCell::new(Vec::new());
    static MENU: RefCell<MenuState> = RefCell::new(MenuState { status: String::new(), autostart: false, swap_ab: false });
    static TASKBAR_CREATED: RefCell<u32> = RefCell::new(0);
    static ICON: RefCell<HICON> = RefCell::new(null_mut());
}

pub fn take_actions() -> Vec<Action> {
    ACTIONS.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

fn push(a: Action) {
    ACTIONS.with(|v| v.borrow_mut().push(a));
}

pub fn with_menu<R>(f: impl FnOnce(&mut MenuState) -> R) -> R {
    MENU.with(|m| f(&mut m.borrow_mut()))
}

pub struct Tray {
    pub hwnd: HWND,
}

impl Tray {
    pub fn create() -> Option<Tray> {
        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let class = wide("SN30XInputTray");
            let icon = LoadImageW(hinst, 1 as _, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), 0) as HICON;
            ICON.with(|i| *i.borrow_mut() = icon);
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: hinst,
                lpszClassName: class.as_ptr(),
                hIcon: icon,
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            let title = wide(APP_NAME);
            let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), hinst, std::ptr::null());
            if hwnd.is_null() {
                return None;
            }
            let tc = wide("TaskbarCreated");
            TASKBAR_CREATED.with(|t| *t.borrow_mut() = RegisterWindowMessageW(tc.as_ptr()));
            let tray = Tray { hwnd };
            tray.add_icon();
            Some(tray)
        }
    }

    fn base_nid(&self) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = 1;
        nid
    }

    fn add_icon(&self) {
        add_icon_for(self.hwnd);
    }

    pub fn set_tooltip(&self, text: &str) {
        let mut nid = self.base_nid();
        nid.uFlags = NIF_TIP;
        fill_wide(&mut nid.szTip, &format!("{APP_NAME} — {text}"));
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }

    pub fn notify(&self, title: &str, text: &str, warning: bool) {
        let mut nid = self.base_nid();
        nid.uFlags = NIF_INFO;
        fill_wide(&mut nid.szInfoTitle, title);
        fill_wide(&mut nid.szInfo, text);
        nid.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let nid = self.base_nid();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
            DestroyWindow(self.hwnd);
        }
    }
}

fn add_icon_for(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = ICON.with(|i| *i.borrow());
    let status = with_menu(|m| m.status.clone());
    fill_wide(&mut nid.szTip, &format!("{APP_NAME} — {status}"));
    unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
}

fn append(menu: HMENU, id: usize, text: &str, flags: u32) {
    let t = wide(text);
    unsafe { AppendMenuW(menu, MF_STRING | flags, id, t.as_ptr()) };
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        let (status, autostart, swap) = with_menu(|m| (m.status.clone(), m.autostart, m.swap_ab));
        append(menu, ID_STATUS, &status, MF_GRAYED);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        append(menu, ID_HIDE, "Masquer la manette d'origine aux jeux (HidHide)…", 0);
        append(menu, ID_UNHIDE, "Ne plus masquer la manette d'origine…", 0);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        append(menu, ID_SWAP_AB, "Inverser A/B et X/Y (disposition Nintendo)", if swap { MF_CHECKED } else { 0 });
        append(menu, ID_AUTOSTART, "Démarrer avec Windows", if autostart { MF_CHECKED } else { 0 });
        append(menu, ID_LOGS, "Ouvrir le journal", 0);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        append(menu, ID_QUIT, "Quitter", 0);

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, std::ptr::null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        match cmd as usize {
            ID_HIDE => push(Action::Hide),
            ID_UNHIDE => push(Action::Unhide),
            ID_AUTOSTART => push(Action::ToggleAutostart),
            ID_SWAP_AB => push(Action::ToggleSwapAB),
            ID_LOGS => push(Action::OpenLogs),
            ID_QUIT => push(Action::Quit),
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let tb = TASKBAR_CREATED.with(|t| *t.borrow());
    if msg == tb && tb != 0 {
        add_icon_for(hwnd);
        return 0;
    }
    match msg {
        WM_TRAY => {
            let ev = (lparam & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP || ev == WM_CONTEXTMENU {
                show_menu(hwnd);
            }
            0
        }
        WM_ELEVATED_DONE => {
            push(Action::ElevatedDone(wparam as u32, lparam as i32));
            0
        }
        WM_ENDSESSION | WM_CLOSE => {
            push(Action::Quit);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
