//! SN30 XInput — fait apparaître une 8BitDo SN30 Pro (xCloud / mode Android) comme une
//! manette Xbox 360 (XInput) grâce à ViGEmBus. Tourne dans la zone de notification.
#![windows_subsystem = "windows"]

mod hidhide;
mod native;
mod sdl;
mod tray;
mod util;

use std::collections::HashSet;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::Console::{AllocConsole, AttachConsole, ATTACH_PARENT_PROCESS};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use tray::{Action, Tray, WM_ELEVATED_DONE};
use util::{wide, APP_NAME};

const OP_HIDE: u32 = 1;
const OP_UNHIDE: u32 = 2;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let debug = args.iter().any(|a| a == "--debug");
    if debug {
        unsafe {
            if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
                AllocConsole();
            }
        }
    }
    util::log_init(debug);

    // ---- Modes en ligne de commande (utilisés par l'installateur / en mode élevé) ----
    let parse_ids = |i: usize| -> Option<(u16, u16)> {
        Some((u16::from_str_radix(args.get(i)?, 16).ok()?, u16::from_str_radix(args.get(i + 1)?, 16).ok()?))
    };
    match args.first().map(String::as_str) {
        Some("--register-app") => std::process::exit(hidhide::register_app()),
        Some("--unregister-app") => std::process::exit(hidhide::unregister_app()),
        Some("--hidhide-hide") => {
            let code = parse_ids(1).map(|(v, p)| hidhide::hide(v, p)).unwrap_or(hidhide::EXIT_FAIL);
            std::process::exit(code)
        }
        Some("--hidhide-unhide") => {
            let code = parse_ids(1).map(|(v, p)| hidhide::unhide(v, p)).unwrap_or(hidhide::EXIT_FAIL);
            std::process::exit(code)
        }
        Some("--unhide-last") => {
            let code = util::last_device().map(|(v, p)| hidhide::unhide(v, p)).unwrap_or(hidhide::EXIT_NO_DEVICE);
            std::process::exit(code)
        }
        Some("--autostart") => {
            let on = args.get(1).map(|s| s == "on").unwrap_or(true);
            util::set_autostart(on);
            return;
        }
        _ => {}
    }

    // ---- Instance unique ----
    let mutex_name = wide("Local\\Poste2Travail.SN30XInput");
    unsafe {
        CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            msgbox("SN30 XInput est déjà lancé (icône dans la zone de notification).", false);
            return;
        }
    }

    logf!("=== {APP_NAME} {} démarré ===", env!("CARGO_PKG_VERSION"));

    sdl::set_hint("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    sdl::set_hint("SDL_JOYSTICK_THREAD", "1");
    if let Err(e) = sdl::init() {
        logf!("SDL_Init a échoué : {e}");
        msgbox(&format!("Impossible d'initialiser SDL : {e}"), true);
        return;
    }
    load_mappings();

    let Some(tray) = Tray::create() else {
        logf!("Création de l'icône de notification impossible");
        return;
    };
    tray::with_menu(|m| {
        m.autostart = util::autostart_enabled();
        m.swap_ab = util::get_flag("SwapAB");
    });

    let mut bridge = Bridge::new(debug);
    bridge.set_status(&tray, "En attente de la manette…");

    unsafe { timeBeginPeriod(1) };
    'outer: loop {
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break 'outer;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        for action in tray::take_actions() {
            match action {
                Action::Quit => break 'outer,
                Action::OpenLogs => open_path(&util::log_path().to_string_lossy()),
                Action::ToggleAutostart => {
                    let on = !util::autostart_enabled();
                    util::set_autostart(on);
                    tray::with_menu(|m| m.autostart = util::autostart_enabled());
                }
                Action::ToggleSwapAB => {
                    bridge.swap_ab = !bridge.swap_ab;
                    util::set_flag("SwapAB", bridge.swap_ab);
                    tray::with_menu(|m| m.swap_ab = bridge.swap_ab);
                }
                Action::Hide | Action::Unhide => {
                    let ids = bridge.current_ids().or_else(util::last_device);
                    match ids {
                        None => tray.notify(APP_NAME, "Allume et connecte d'abord la manette.", true),
                        Some((v, p)) => {
                            let (op, flag) = if action == Action::Hide { (OP_HIDE, "--hidhide-hide") } else { (OP_UNHIDE, "--hidhide-unhide") };
                            run_elevated(tray.hwnd, op, &format!("{flag} {v:04X} {p:04X}"));
                        }
                    }
                }
                Action::ElevatedDone(op, code) => {
                    let (msg, warn) = match (op, code) {
                        (OP_HIDE, hidhide::EXIT_OK) => ("Manette d'origine masquée : les jeux ne voient plus que la manette Xbox virtuelle.", false),
                        (OP_UNHIDE, hidhide::EXIT_OK) => ("La manette d'origine est de nouveau visible par les jeux.", false),
                        (_, hidhide::EXIT_NO_CLI) => ("HidHide n'est pas installé. Relance l'installateur de SN30 XInput.", true),
                        (_, hidhide::EXIT_NO_DEVICE) => ("Manette introuvable : allume-la puis réessaie.", true),
                        (_, -1) => ("Opération annulée.", true),
                        _ => ("L'opération HidHide a échoué (voir le journal). Un redémarrage peut être nécessaire après l'installation de HidHide.", true),
                    };
                    logf!("Opération élevée {op} -> {code}");
                    tray.notify(APP_NAME, msg, warn);
                }
            }
        }

        bridge.tick(&tray);

        unsafe {
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 4, QS_ALLINPUT);
        }
    }
    unsafe { timeEndPeriod(1) };

    drop(bridge);
    sdl::quit();
    drop(tray);
    logf!("=== Arrêt ===");
}

fn msgbox(text: &str, error: bool) {
    let t = wide(text);
    let c = wide(APP_NAME);
    unsafe {
        MessageBoxW(null_mut(), t.as_ptr(), c.as_ptr(), if error { MB_ICONERROR } else { MB_ICONINFORMATION });
    }
}

fn open_path(p: &str) {
    let verb = wide("open");
    let file = wide(p);
    unsafe {
        ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

/// Relance ce programme en administrateur (UAC) dans un thread, puis poste le code de sortie.
fn run_elevated(hwnd: HWND, op: u32, params: &str) {
    let hwnd_val = hwnd as isize;
    let params = params.to_string();
    std::thread::spawn(move || unsafe {
        let exe = wide(&util::exe_path().to_string_lossy());
        let verb = wide("runas");
        let p = wide(&params);
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = exe.as_ptr();
        sei.lpParameters = p.as_ptr();
        sei.nShow = SW_HIDE;
        let code: i32 = if ShellExecuteExW(&mut sei) == 0 || sei.hProcess.is_null() {
            -1
        } else {
            WaitForSingleObject(sei.hProcess, INFINITE);
            let mut c = 0u32;
            GetExitCodeProcess(sei.hProcess, &mut c);
            CloseHandle(sei.hProcess);
            c as i32
        };
        PostMessageW(hwnd_val as HWND, WM_ELEVATED_DONE, op as usize, code as isize);
    });
}

/// Charge des correspondances SDL supplémentaires (format gamecontrollerdb) si présentes.
fn load_mappings() {
    let mut files = vec![util::data_dir().join("mappings.txt")];
    if let Some(dir) = util::exe_path().parent() {
        files.push(dir.join("gamecontrollerdb.txt"));
    }
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let mut n = 0;
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.contains("platform:") && !line.contains("platform:Windows") {
                continue;
            }
            if sdl::add_mapping(line) {
                n += 1;
            }
        }
        logf!("{n} correspondance(s) chargée(s) depuis {}", f.display());
    }
}

// ------------------------------------------------------------------------------------

struct Connected {
    ctrl: sdl::Controller,
    info: sdl::DeviceInfo,
}

struct Bridge {
    pad: Option<Connected>,
    native: Option<native::NativePad>,
    last_raw: Vec<u8>,
    target: Option<Xbox360Wired<Client>>,
    rumble: Arc<AtomicU32>,
    last_rumble: u32,
    last_rumble_sent: Instant,
    last_scan: Instant,
    last_vigem_try: Option<Instant>,
    vigem_warned: bool,
    unknown_logged: HashSet<String>,
    last_report: Option<XGamepad>,
    status: String,
    swap_ab: bool,
    debug: bool,
}

fn is_virtual_or_xinput(d: &sdl::DeviceInfo) -> bool {
    let n = d.name.to_lowercase();
    (d.vid == 0x045E && d.pid == 0x028E) || n.contains("xbox 360") || n.starts_with("xinput")
}

impl Bridge {
    fn new(debug: bool) -> Self {
        Bridge {
            pad: None,
            native: None,
            last_raw: Vec::new(),
            target: None,
            rumble: Arc::new(AtomicU32::new(0)),
            last_rumble: 0,
            last_rumble_sent: Instant::now(),
            last_scan: Instant::now() - Duration::from_secs(10),
            last_vigem_try: None,
            vigem_warned: false,
            unknown_logged: HashSet::new(),
            last_report: None,
            status: String::new(),
            swap_ab: util::get_flag("SwapAB"),
            debug,
        }
    }

    fn current_ids(&self) -> Option<(u16, u16)> {
        if self.native.is_some() {
            return Some((native::VID, native::PID));
        }
        self.pad.as_ref().map(|c| (c.info.vid, c.info.pid))
    }

    fn set_status(&mut self, tray: &Tray, s: &str) {
        if self.status != s {
            self.status = s.to_string();
            logf!("État : {s}");
            tray.set_tooltip(s);
            tray::with_menu(|m| m.status = s.to_string());
        }
    }

    fn scan(&mut self, tray: &Tray) {
        for d in sdl::devices() {
            if is_virtual_or_xinput(&d) || native::is_native(d.vid, d.pid) {
                continue;
            }
            if !d.is_controller {
                if self.unknown_logged.insert(d.guid.clone()) {
                    logf!(
                        "Périphérique non reconnu comme manette : « {} » VID={:04X} PID={:04X} GUID={}. \
                         Ajoute une ligne de correspondance SDL dans {}",
                        d.name, d.vid, d.pid, d.guid, util::data_dir().join("mappings.txt").display()
                    );
                    tray.notify(APP_NAME, &format!("« {} » détecté mais non reconnu. Voir le journal.", d.name), true);
                }
                continue;
            }
            match sdl::Controller::open(d.index) {
                Ok(ctrl) => {
                    logf!("Manette ouverte : « {} » VID={:04X} PID={:04X} GUID={}", ctrl.name(), d.vid, d.pid, d.guid);
                    logf!("Correspondance SDL : {}", ctrl.mapping());
                    util::save_last_device(d.vid, d.pid);
                    tray.notify(APP_NAME, &format!("« {} » connectée.", d.name), false);
                    self.pad = Some(Connected { ctrl, info: d });
                    self.last_report = None;
                    return;
                }
                Err(e) => logf!("Ouverture de « {} » impossible : {e}", d.name),
            }
        }
    }

    fn ensure_target(&mut self, tray: &Tray) {
        if self.target.is_some() {
            return;
        }
        if let Some(t) = self.last_vigem_try {
            if t.elapsed() < Duration::from_secs(5) {
                return;
            }
        }
        self.last_vigem_try = Some(Instant::now());
        let res = (|| -> Result<Xbox360Wired<Client>, vigem_client::Error> {
            let client = Client::connect()?;
            let mut t = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
            t.plugin()?;
            t.wait_ready()?;
            Ok(t)
        })();
        match res {
            Ok(mut t) => {
                logf!("Manette Xbox 360 virtuelle branchée");
                self.rumble.store(0, Ordering::Relaxed);
                match t.request_notification() {
                    Ok(req) => {
                        let r = self.rumble.clone();
                        req.spawn_thread(move |_, n| {
                            r.store(((n.large_motor as u32) << 8) | n.small_motor as u32, Ordering::Relaxed);
                        });
                    }
                    Err(e) => logf!("Vibrations indisponibles : {e:?}"),
                }
                self.target = Some(t);
                self.vigem_warned = false;
            }
            Err(e) => {
                logf!("ViGEmBus indisponible : {e:?}");
                if !self.vigem_warned {
                    self.vigem_warned = true;
                    tray.notify(APP_NAME, "Le pilote ViGEmBus est introuvable. Réinstalle SN30 XInput puis redémarre.", true);
                }
            }
        }
    }

    fn disconnect(&mut self, tray: &Tray) {
        if let Some(c) = self.pad.take() {
            logf!("Manette déconnectée : « {} »", c.info.name);
            tray.notify(APP_NAME, "Manette déconnectée.", false);
        }
        if self.native.take().is_some() {
            logf!("SN30 Pro (HID direct) déconnectée");
            tray.notify(APP_NAME, "Manette déconnectée.", false);
        }
        // Débrancher la manette virtuelle pour que les jeux voient la déconnexion
        self.target = None;
        self.last_report = None;
        self.last_rumble = 0;
    }

    fn tick(&mut self, tray: &Tray) {
        sdl::pump();

        if self.pad.as_ref().map(|c| !c.ctrl.attached()).unwrap_or(false)
            || self.native.as_ref().map(|n| !n.alive()).unwrap_or(false)
        {
            self.disconnect(tray);
        }

        if self.pad.is_none() && self.native.is_none() {
            if self.last_scan.elapsed() >= Duration::from_millis(1000) {
                self.last_scan = Instant::now();
                if let Some(n) = native::connect() {
                    util::save_last_device(native::VID, native::PID);
                    tray.notify(APP_NAME, "8BitDo SN30 Pro connectée.", false);
                    self.native = Some(n);
                    self.last_report = None;
                } else {
                    self.scan(tray);
                }
            }
            if self.pad.is_none() && self.native.is_none() {
                self.set_status(tray, "En attente de la manette…");
                return;
            }
        }

        self.ensure_target(tray);
        let name = if self.native.is_some() {
            "8BitDo SN30 Pro".to_string()
        } else {
            self.pad.as_ref().map(|c| c.info.name.clone()).unwrap_or_default()
        };
        if self.target.is_none() {
            self.set_status(tray, "ViGEmBus manquant — pas de sortie XInput");
            return;
        }
        self.set_status(tray, &format!("Actif : {name} → Xbox 360"));

        let report = if let Some(n) = self.native.as_mut() {
            let Some(raw) = n.take_new() else { return };
            if self.debug && raw != self.last_raw {
                let hex: Vec<String> = raw.iter().map(|b| format!("{b:02X}")).collect();
                println!("brut : {}", hex.join(" "));
            }
            self.last_raw = raw;
            match native::parse(&self.last_raw, self.swap_ab) {
                Some(r) => r,
                None => return,
            }
        } else {
            self.build_report()
        };
        if self.last_report != Some(report) {
            if let Some(t) = self.target.as_mut() {
                if let Err(e) = t.update(&report) {
                    logf!("Envoi à ViGEm échoué : {e:?}");
                    self.target = None;
                    return;
                }
            }
            if self.debug {
                println!(
                    "boutons={:#06x} LT={:3} RT={:3} L=({:6},{:6}) R=({:6},{:6})",
                    report.buttons.raw, report.left_trigger, report.right_trigger,
                    report.thumb_lx, report.thumb_ly, report.thumb_rx, report.thumb_ry
                );
            }
            self.last_report = Some(report);
        }

        // Vibrations : jeu -> manette virtuelle -> vraie manette
        let r = self.rumble.load(Ordering::Relaxed);
        let refresh = r != 0 && self.last_rumble_sent.elapsed() > Duration::from_secs(5);
        if r != self.last_rumble || refresh {
            if let Some(c) = &self.pad {
                let large = ((r >> 8) & 0xFF) as u16 * 257;
                let small = (r & 0xFF) as u16 * 257;
                c.ctrl.rumble(large, small, if r == 0 { 0 } else { 10_000 });
            }
            self.last_rumble = r;
            self.last_rumble_sent = Instant::now();
        }
    }

    fn build_report(&self) -> XGamepad {
        let c = &self.pad.as_ref().unwrap().ctrl;
        let (a, b, x, y) = if self.swap_ab {
            (sdl::BTN_B, sdl::BTN_A, sdl::BTN_Y, sdl::BTN_X)
        } else {
            (sdl::BTN_A, sdl::BTN_B, sdl::BTN_X, sdl::BTN_Y)
        };
        let map = [
            (a, XButtons::A),
            (b, XButtons::B),
            (x, XButtons::X),
            (y, XButtons::Y),
            (sdl::BTN_LEFTSHOULDER, XButtons::LB),
            (sdl::BTN_RIGHTSHOULDER, XButtons::RB),
            (sdl::BTN_BACK, XButtons::BACK),
            (sdl::BTN_START, XButtons::START),
            (sdl::BTN_GUIDE, XButtons::GUIDE),
            (sdl::BTN_LEFTSTICK, XButtons::LTHUMB),
            (sdl::BTN_RIGHTSTICK, XButtons::RTHUMB),
            (sdl::BTN_DPAD_UP, XButtons::UP),
            (sdl::BTN_DPAD_DOWN, XButtons::DOWN),
            (sdl::BTN_DPAD_LEFT, XButtons::LEFT),
            (sdl::BTN_DPAD_RIGHT, XButtons::RIGHT),
        ];
        let mut raw = 0u16;
        for (sb, xb) in map {
            if c.button(sb) {
                raw |= xb;
            }
        }
        // SDL : Y positif vers le bas ; XInput : Y positif vers le haut
        let inv = |v: i16| if v == i16::MIN { i16::MAX } else { -v };
        let trig = |v: i16| ((v.max(0) as u32 * 255) / 32767) as u8;
        XGamepad {
            buttons: XButtons { raw },
            left_trigger: trig(c.axis(sdl::AXIS_TRIGGERLEFT)),
            right_trigger: trig(c.axis(sdl::AXIS_TRIGGERRIGHT)),
            thumb_lx: c.axis(sdl::AXIS_LEFTX),
            thumb_ly: inv(c.axis(sdl::AXIS_LEFTY)),
            thumb_rx: c.axis(sdl::AXIS_RIGHTX),
            thumb_ry: inv(c.axis(sdl::AXIS_RIGHTY)),
        }
    }
}
