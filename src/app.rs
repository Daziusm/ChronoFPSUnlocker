use crate::engine::{self, Cap, Error, UNLIMITED};
use crate::panel::{Hit, Panel, View, AWAY, CAPS};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem::zeroed;
use std::ptr::{null, null_mut, without_provenance};
use std::time::{Duration, Instant};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: *const u16 = w!("NimbusFPSUnlocker");
const KEY: *const u16 = w!("Software\\NimbusFPSUnlocker");
pub const TRAY: u32 = WM_APP;
const CLOSE: u32 = WM_APP + 1;

const GAMES: usize = 1;
const PANEL: usize = 2;
const FOCUS: usize = 3;

const MONITOR: usize = 1;
const POWER: usize = 2;
const EXIT: usize = 3;

const MAX_TRIES: u32 = 15;

#[derive(Clone, Copy)]
struct Settings {
    cap: u32,
    match_monitor: bool,
    save_power: bool,
}

impl Settings {
    fn load() -> Settings {
        Settings {
            cap: load(w!("Cap"))
                .filter(|cap| CAPS.contains(cap))
                .unwrap_or(240),
            match_monitor: load(w!("MatchMonitor")) != Some(0),
            save_power: load(w!("SavePower")) == Some(1),
        }
    }

    fn save(&self) {
        save(w!("Cap"), self.cap);
        save(w!("MatchMonitor"), self.match_monitor as u32);
        save(w!("SavePower"), self.save_power as u32);
    }

    fn change(&mut self, hit: Hit) {
        match hit {
            Hit::Cap(cap) => (self.cap, self.match_monitor) = (cap, false),
            Hit::Monitor => self.match_monitor ^= true,
            Hit::Power => self.save_power ^= true,
        }
    }

    fn fps(&self, hertz: u32, away: bool) -> u32 {
        if away && self.save_power {
            AWAY
        } else if self.match_monitor {
            hertz
        } else {
            self.cap
        }
    }
}

#[derive(Default)]
struct Focus {
    pid: u32,
    left: Option<Instant>,
}

impl Focus {
    fn update(&mut self, pid: u32, game: bool, now: Instant) -> bool {
        if pid == self.pid {
            self.left = None;
            return false;
        }
        let left = *self.left.get_or_insert(now);
        if !game && now.duration_since(left) < Duration::from_secs(1) {
            return false;
        }
        *self = Focus { pid, left: None };
        true
    }
}

enum State {
    Loading(u32),
    Ready(Cap, u32),
    Failed,
}

struct Game {
    pid: u32,
    state: State,
}

struct App {
    window: HWND,
    settings: Settings,
    hertz: u32,
    games: Vec<Game>,
    focus: Focus,
    panel: Option<Panel>,
    closed: Option<Instant>,
    counts: VecDeque<(Instant, u32)>,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

fn app<T>(act: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(act))
}

pub fn run() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let mut class: WNDCLASSW = zeroed();
        class.lpfnWndProc = Some(on_message);
        class.hInstance = instance;
        class.lpszClassName = CLASS;
        class.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            w!("Nimbus FPS Unlocker"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );

        let mut app = App {
            window,
            settings: Settings::load(),
            hertz: hertz(),
            games: Vec::new(),
            focus: Focus::default(),
            panel: None,
            closed: None,
            counts: VecDeque::new(),
        };
        app.tray(NIM_ADD, None);
        app.watch();
        APP.set(Some(app));
        SetTimer(window, GAMES, 2000, None);
        PostMessageW(window, WM_TIMER, GAMES, 0);
        PostMessageW(window, TRAY, 0, WM_LBUTTONUP as LPARAM);

        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match (message, wparam) {
        (WM_TIMER, GAMES) => _ = app(App::refresh),
        (WM_TIMER, PANEL) => _ = app(App::count),
        (WM_TIMER, FOCUS) => _ = app(App::look),
        (TRAY, _) if lparam as u32 == WM_LBUTTONUP => _ = app(App::toggle),
        (TRAY, _) if lparam as u32 == WM_RBUTTONUP => menu(window),
        (WM_ACTIVATE, _) if wparam as u32 & 0xFFFF == WA_INACTIVE => {
            _ = PostMessageW(window, CLOSE, 0, 0)
        }
        (CLOSE, _) | (WM_KEYDOWN, 0x1B) => _ = app(App::close),
        (WM_MOUSEMOVE, _) => _ = app(App::paint),
        (WM_LBUTTONDOWN, _) => _ = app(|app| app.click(lparam as i16, (lparam >> 16) as i16)),
        (WM_DISPLAYCHANGE, _) => {
            app(|app| {
                app.hertz = hertz();
                app.apply();
            });
        }
        (WM_DESTROY, _) => PostQuitMessage(0),
        _ if message == RegisterWindowMessageW(w!("TaskbarCreated")) => {
            _ = app(|app| app.tray(NIM_ADD, None))
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    0
}

unsafe fn menu(window: HWND) {
    let Some((settings, hertz)) = app(|app| (app.settings, app.hertz)) else {
        return;
    };
    let menu = CreatePopupMenu();
    let add = |id: usize, on: bool, name: &str| {
        let check = if on { MF_CHECKED } else { 0 };
        AppendMenuW(menu, check, id, wide(name).as_ptr());
    };
    let line = || AppendMenuW(menu, MF_SEPARATOR, 0, null());
    for cap in CAPS {
        let on = !settings.match_monitor && settings.cap == cap;
        add(cap as usize, on, &label(cap));
    }
    line();
    let name = format!("Match my monitor ({hertz} Hz)");
    add(MONITOR, settings.match_monitor, &name);
    let name = format!("Save power when tabbed out ({AWAY} FPS)");
    add(POWER, settings.save_power, &name);
    line();
    add(EXIT, false, "Exit");

    let mut mouse = zeroed();
    GetCursorPos(&mut mouse);
    SetForegroundWindow(window);
    let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN;
    let pick = TrackPopupMenu(menu, flags, mouse.x, mouse.y, 0, window, null());
    DestroyMenu(menu);
    let hit = match pick as usize {
        0 => return,
        EXIT => {
            app(App::exit);
            DestroyWindow(window);
            return;
        }
        MONITOR => Hit::Monitor,
        POWER => Hit::Power,
        cap => Hit::Cap(cap as u32),
    };
    app(|app| app.change(hit));
}

impl App {
    fn refresh(&mut self) {
        let open = engine::games();
        self.games.retain(|game| open.contains(&game.pid));
        for pid in open {
            if !self.games.iter().any(|game| game.pid == pid) {
                let state = State::Loading(1);
                self.games.push(Game { pid, state });
            }
        }
        let mut failed = None;
        for game in &mut self.games {
            let State::Loading(tries) = game.state else {
                continue;
            };
            game.state = match Cap::find(game.pid) {
                Ok(cap) => State::Ready(cap, 0),
                Err(Error::NotFound) if tries < MAX_TRIES => State::Loading(tries + 1),
                Err(error) => {
                    failed = Some(error);
                    State::Failed
                }
            };
        }
        if failed.is_some() {
            self.tray(NIM_MODIFY, failed);
        }
        self.apply();
    }

    fn apply(&mut self) {
        let mut failed = None;
        for game in &mut self.games {
            let away = self.focus.pid != 0 && self.focus.pid != game.pid;
            let want = self.settings.fps(self.hertz, away);
            let State::Ready(cap, set) = &mut game.state else {
                continue;
            };
            if *set == want {
                continue;
            }
            match cap.set(want) {
                Ok(()) => *set = want,
                Err(Error::NotFound) => game.state = State::Loading(1),
                Err(error) => {
                    failed = Some(error);
                    game.state = State::Failed;
                }
            }
        }
        if failed.is_some() {
            self.tray(NIM_MODIFY, failed);
        }
    }

    fn change(&mut self, hit: Hit) {
        self.settings.change(hit);
        self.settings.save();
        self.watch();
        self.tray(NIM_MODIFY, None);
        self.apply();
        self.paint();
    }

    fn click(&mut self, x: i16, y: i16) {
        let hit = self.panel.as_ref().and_then(|panel| panel.hit(x, y));
        if let Some(hit) = hit {
            self.change(hit);
        }
    }

    fn watch(&mut self) {
        if self.settings.save_power {
            unsafe { SetTimer(self.window, FOCUS, 200, None) };
        } else {
            unsafe { KillTimer(self.window, FOCUS) };
            self.focus = Focus::default();
        }
    }

    fn look(&mut self) {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
        if pid == 0 || pid == unsafe { GetCurrentProcessId() } {
            return;
        }
        let game = self.games.iter().any(|game| game.pid == pid);
        if self.focus.update(pid, game, Instant::now()) {
            self.apply();
        }
    }

    fn toggle(&mut self) {
        let recent = |at: Instant| at.elapsed() < Duration::from_millis(300);
        if self.closed.is_some_and(recent) {
            return;
        }
        if self.panel.is_some() {
            return self.close();
        }
        self.panel = Some(Panel::new(self.window));
        self.counts.clear();
        self.count();
        unsafe {
            ShowWindow(self.window, SW_SHOW);
            SetForegroundWindow(self.window);
            SetTimer(self.window, PANEL, 250, None);
        }
    }

    fn close(&mut self) {
        if self.panel.take().is_some() {
            self.closed = Some(Instant::now());
            unsafe {
                KillTimer(self.window, PANEL);
                ShowWindow(self.window, SW_HIDE);
            }
        }
    }

    fn count(&mut self) {
        let frames = self.games.iter().find_map(|game| match &game.state {
            State::Ready(cap, _) => cap.frames(),
            _ => None,
        });
        match frames {
            Some(frames) => self.counts.push_back((Instant::now(), frames)),
            None => self.counts.clear(),
        }
        if self.counts.len() > 5 {
            self.counts.pop_front();
        }
        self.paint();
    }

    fn paint(&mut self) {
        let Some(panel) = &mut self.panel else { return };
        panel.draw(View {
            fps: rate(&self.counts),
            note: match self.games.first().map(|game| &game.state) {
                None => "Waiting for Nimbus",
                Some(State::Loading(_)) => "The game is loading",
                Some(State::Ready(..)) => "Counting frames",
                Some(State::Failed) => "Could not change this game",
            },
            cap: self.settings.fps(self.hertz, false),
            hertz: self.hertz,
            match_monitor: self.settings.match_monitor,
            save_power: self.settings.save_power,
        });
    }

    fn tray(&self, action: NOTIFY_ICON_MESSAGE, error: Option<Error>) {
        unsafe {
            let mut icon: NOTIFYICONDATAW = zeroed();
            icon.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            icon.hWnd = self.window;
            icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            icon.uCallbackMessage = TRAY;
            let (exe, size) = (GetModuleHandleW(null()), GetSystemMetrics(SM_CXSMICON));
            let id = without_provenance(1);
            icon.hIcon = LoadImageW(exe, id, IMAGE_ICON, size, size, LR_SHARED);
            let fps = label(self.settings.fps(self.hertz, false));
            copy(&mut icon.szTip, &format!("Nimbus FPS Unlocker: {fps}"));
            if let Some(error) = error {
                icon.uFlags |= NIF_INFO;
                icon.dwInfoFlags = NIIF_WARNING;
                copy(&mut icon.szInfoTitle, "The FPS cap was not changed");
                let text = match error {
                    Error::Refused => "Access to the game was refused.",
                    Error::NotFound => "Could not find it. Nimbus may have updated.",
                };
                copy(&mut icon.szInfo, text);
            }
            Shell_NotifyIconW(action, &icon);
        }
    }

    fn exit(&mut self) {
        self.close();
        for game in self.games.drain(..) {
            if let State::Ready(cap, _) = game.state {
                _ = cap.set(60);
            }
        }
        self.tray(NIM_DELETE, None);
    }
}

fn load(name: *const u16) -> Option<u32> {
    let mut value = 0u32;
    let mut size = 4;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            name,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    (status == ERROR_SUCCESS).then_some(value)
}

fn save(name: *const u16, value: u32) {
    let value = (&raw const value).cast();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, name, REG_DWORD, value, 4) };
}

fn rate(counts: &VecDeque<(Instant, u32)>) -> Option<u32> {
    let ((start, first), (end, last)) = (counts.front()?, counts.back()?);
    let time = end.duration_since(*start).as_secs_f64();
    let frames = last.checked_sub(*first)?;
    (time > 0.2).then(|| (frames as f64 / time).round() as u32)
}

fn label(cap: u32) -> String {
    match cap {
        UNLIMITED => "Unlimited".into(),
        _ => format!("{cap} FPS"),
    }
}

fn hertz() -> u32 {
    unsafe {
        let mut mode: DEVMODEW = zeroed();
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        EnumDisplaySettingsW(null(), ENUM_CURRENT_SETTINGS, &mut mode);
        match mode.dmDisplayFrequency {
            0..30 => 60,
            hertz => hertz,
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn copy(field: &mut [u16], text: &str) {
    let end = field.len() - 1;
    for (to, from) in field[..end].iter_mut().zip(text.encode_utf16()) {
        *to = from;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings() {
        let mut settings = Settings {
            cap: 240,
            match_monitor: true,
            save_power: false,
        };
        assert_eq!(settings.fps(165, false), 165);
        settings.change(Hit::Cap(120));
        assert_eq!(settings.fps(165, false), 120);
        assert_eq!(settings.fps(165, true), 120);
        settings.change(Hit::Power);
        assert_eq!(settings.fps(165, true), AWAY);
        assert_eq!(settings.fps(165, false), 120);
        settings.change(Hit::Monitor);
        assert_eq!(settings.fps(165, false), 165);
    }

    #[test]
    fn alt_tab() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut focus = Focus::default();
        assert!(focus.update(7, true, at(0)));
        assert!(!focus.update(8, false, at(200)));
        assert!(!focus.update(7, true, at(400)));
        assert!(!focus.update(8, false, at(1000)));
        assert!(!focus.update(8, false, at(1800)));
        assert!(focus.update(8, false, at(2000)));
        assert!(focus.update(7, true, at(2200)));
    }

    #[test]
    fn fps() {
        let start = Instant::now();
        let rate = |counts: &[(u64, u32)]| {
            let at = |&(ms, count)| (start + Duration::from_millis(ms), count);
            rate(&counts.iter().map(at).collect())
        };
        assert_eq!(rate(&[]), None);
        assert_eq!(rate(&[(0, 5)]), None);
        assert_eq!(rate(&[(0, 100), (500, 130), (1000, 160)]), Some(60));
        assert_eq!(rate(&[(0, 100), (1000, 100)]), Some(0));
        assert_eq!(rate(&[(0, 100), (1000, 3)]), None);
    }
}
