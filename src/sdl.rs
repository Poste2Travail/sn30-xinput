//! Liaison minimale vers SDL2 (liée statiquement) : uniquement l'API GameController.
#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_int, CStr, CString};

#[repr(C)]
pub struct SDL_GameController {
    _p: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SDL_JoystickGUID {
    pub data: [u8; 16],
}

pub const SDL_INIT_JOYSTICK: u32 = 0x0000_0200;
pub const SDL_INIT_GAMECONTROLLER: u32 = 0x0000_2000;
pub const SDL_INIT_EVENTS: u32 = 0x0000_4000;

// SDL_GameControllerButton
pub const BTN_A: c_int = 0;
pub const BTN_B: c_int = 1;
pub const BTN_X: c_int = 2;
pub const BTN_Y: c_int = 3;
pub const BTN_BACK: c_int = 4;
pub const BTN_GUIDE: c_int = 5;
pub const BTN_START: c_int = 6;
pub const BTN_LEFTSTICK: c_int = 7;
pub const BTN_RIGHTSTICK: c_int = 8;
pub const BTN_LEFTSHOULDER: c_int = 9;
pub const BTN_RIGHTSHOULDER: c_int = 10;
pub const BTN_DPAD_UP: c_int = 11;
pub const BTN_DPAD_DOWN: c_int = 12;
pub const BTN_DPAD_LEFT: c_int = 13;
pub const BTN_DPAD_RIGHT: c_int = 14;
pub const BTN_MISC1: c_int = 15;

// SDL_GameControllerAxis
pub const AXIS_LEFTX: c_int = 0;
pub const AXIS_LEFTY: c_int = 1;
pub const AXIS_RIGHTX: c_int = 2;
pub const AXIS_RIGHTY: c_int = 3;
pub const AXIS_TRIGGERLEFT: c_int = 4;
pub const AXIS_TRIGGERRIGHT: c_int = 5;

extern "C" {
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> c_int;
    fn SDL_Init(flags: u32) -> c_int;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_PumpEvents();
    fn SDL_FlushEvents(min: u32, max: u32);
    fn SDL_NumJoysticks() -> c_int;
    fn SDL_IsGameController(index: c_int) -> c_int;
    fn SDL_JoystickNameForIndex(index: c_int) -> *const c_char;
    fn SDL_JoystickGetDeviceVendor(index: c_int) -> u16;
    fn SDL_JoystickGetDeviceProduct(index: c_int) -> u16;
    fn SDL_JoystickGetDeviceGUID(index: c_int) -> SDL_JoystickGUID;
    fn SDL_JoystickGetGUIDString(guid: SDL_JoystickGUID, buf: *mut c_char, len: c_int);
    fn SDL_GameControllerOpen(index: c_int) -> *mut SDL_GameController;
    fn SDL_GameControllerClose(c: *mut SDL_GameController);
    fn SDL_GameControllerGetAttached(c: *mut SDL_GameController) -> c_int;
    fn SDL_GameControllerGetButton(c: *mut SDL_GameController, b: c_int) -> u8;
    fn SDL_GameControllerGetAxis(c: *mut SDL_GameController, a: c_int) -> i16;
    fn SDL_GameControllerName(c: *mut SDL_GameController) -> *const c_char;
    fn SDL_GameControllerMapping(c: *mut SDL_GameController) -> *mut c_char;
    fn SDL_GameControllerAddMapping(mapping: *const c_char) -> c_int;
    fn SDL_GameControllerRumble(c: *mut SDL_GameController, low: u16, high: u16, ms: u32) -> c_int;
    fn SDL_free(p: *mut std::ffi::c_void);
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

pub fn set_hint(name: &str, value: &str) {
    let n = CString::new(name).unwrap();
    let v = CString::new(value).unwrap();
    unsafe { SDL_SetHint(n.as_ptr(), v.as_ptr()) };
}

pub fn init() -> Result<(), String> {
    let r = unsafe { SDL_Init(SDL_INIT_JOYSTICK | SDL_INIT_GAMECONTROLLER | SDL_INIT_EVENTS) };
    if r != 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn quit() {
    unsafe { SDL_Quit() }
}

pub fn last_error() -> String {
    cstr(unsafe { SDL_GetError() })
}

/// Met à jour l'état des manettes et vide la file d'événements (on lit l'état directement).
pub fn pump() {
    unsafe {
        SDL_PumpEvents();
        SDL_FlushEvents(0, u32::MAX);
    }
}

pub fn add_mapping(line: &str) -> bool {
    match CString::new(line) {
        Ok(c) => unsafe { SDL_GameControllerAddMapping(c.as_ptr()) >= 0 },
        Err(_) => false,
    }
}

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub index: i32,
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub guid: String,
    pub is_controller: bool,
}

pub fn devices() -> Vec<DeviceInfo> {
    let n = unsafe { SDL_NumJoysticks() };
    (0..n.max(0))
        .map(|i| unsafe {
            let mut buf = [0 as c_char; 40];
            SDL_JoystickGetGUIDString(SDL_JoystickGetDeviceGUID(i), buf.as_mut_ptr(), 40);
            DeviceInfo {
                index: i,
                name: cstr(SDL_JoystickNameForIndex(i)),
                vid: SDL_JoystickGetDeviceVendor(i),
                pid: SDL_JoystickGetDeviceProduct(i),
                guid: cstr(buf.as_ptr()),
                is_controller: SDL_IsGameController(i) != 0,
            }
        })
        .collect()
}

pub struct Controller(*mut SDL_GameController);

impl Controller {
    pub fn open(index: i32) -> Result<Self, String> {
        let p = unsafe { SDL_GameControllerOpen(index) };
        if p.is_null() {
            Err(last_error())
        } else {
            Ok(Controller(p))
        }
    }
    pub fn attached(&self) -> bool {
        unsafe { SDL_GameControllerGetAttached(self.0) != 0 }
    }
    pub fn button(&self, b: c_int) -> bool {
        unsafe { SDL_GameControllerGetButton(self.0, b) != 0 }
    }
    pub fn axis(&self, a: c_int) -> i16 {
        unsafe { SDL_GameControllerGetAxis(self.0, a) }
    }
    pub fn name(&self) -> String {
        cstr(unsafe { SDL_GameControllerName(self.0) })
    }
    pub fn mapping(&self) -> String {
        unsafe {
            let p = SDL_GameControllerMapping(self.0);
            let s = cstr(p);
            if !p.is_null() {
                SDL_free(p as *mut _);
            }
            s
        }
    }
    pub fn rumble(&self, low: u16, high: u16, ms: u32) -> bool {
        unsafe { SDL_GameControllerRumble(self.0, low, high, ms) == 0 }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        unsafe { SDL_GameControllerClose(self.0) }
    }
}
