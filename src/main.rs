#![windows_subsystem = "windows"]
#![allow(non_snake_case)]

mod app;
mod engine;
mod panel;

use std::ptr::{null, null_mut};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, PostMessageW, ASFW_ANY, WM_LBUTTONUP,
};

fn main() {
    unsafe {
        CreateMutexW(null(), 0, w!("NimbusFPSUnlocker"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let running = FindWindowW(app::CLASS, null_mut());
            if !running.is_null() {
                AllowSetForegroundWindow(ASFW_ANY);
                PostMessageW(running, app::TRAY, 0, WM_LBUTTONUP as isize);
            }
            return;
        }
    }
    app::run();
}
