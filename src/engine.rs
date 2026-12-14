use std::ffi::c_void;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};

pub const UNLIMITED: u32 = 10000;

const ANY: i16 = -1;
const CALL: [i16; 18] = [
    0x55, 0x8B, 0xEC, 0xE8, ANY, ANY, ANY, ANY, 0x8A, 0x4D, 0x08, 0x83, 0xC0, 0x04, 0x86, 0x08,
    0x5D, 0xC3,
];
const LOAD: [i16; 8] = [0xA1, ANY, ANY, ANY, ANY, 0x8B, 0x4D, 0xF4];

const DELAYS: u32 = 0x100;
const JOBS: u32 = 0x12C;
const JOB_NAME: u32 = 0x10;
const JOB_VIEW: u32 = 0x28;
const VIEW_FRAMES: u32 = 0x1C8;

#[derive(Debug, PartialEq)]
pub enum Error {
    NotFound,
    Refused,
}

impl Error {
    fn last() -> Error {
        match unsafe { GetLastError() } {
            ERROR_ACCESS_DENIED => Error::Refused,
            _ => Error::NotFound,
        }
    }
}

pub struct Cap {
    pid: u32,
    scheduler: u32,
    delay: u32,
}

impl Cap {
    pub fn find(pid: u32) -> Result<Cap, Error> {
        let game = Process::open(pid, PROCESS_VM_READ)?;
        let scheduler = scheduler(&game, pid).ok_or(Error::NotFound)?;
        let fields: [u8; 0x100] = game.read(scheduler.wrapping_add(DELAYS))?;
        let at = delay_at(&fields).ok_or(Error::NotFound)?;
        Ok(Cap {
            pid,
            scheduler,
            delay: scheduler + DELAYS + at as u32,
        })
    }

    fn get(&self) -> Result<u32, Error> {
        let delay = Process::open(self.pid, PROCESS_VM_READ)?.read(self.delay)?;
        to_fps(f64::from_le_bytes(delay)).ok_or(Error::NotFound)
    }

    pub fn set(&self, fps: u32) -> Result<(), Error> {
        self.get()?;
        let delay = (1.0 / fps as f64).to_le_bytes();
        Process::open(self.pid, PROCESS_VM_WRITE | PROCESS_VM_OPERATION)?.write(self.delay, &delay)
    }

    pub fn frames(&self) -> Option<u32> {
        let game = Process::open(self.pid, PROCESS_VM_READ).ok()?;
        let start = game.int(self.scheduler + JOBS)?;
        let size = game.int(self.scheduler + JOBS + 4)?.checked_sub(start)?;
        let mut jobs = vec![0; size.min(0x10000) as usize];
        game.fill(start, &mut jobs).ok()?;
        let render = jobs.chunks_exact(8).map(int).find(|job| {
            game.read(job.wrapping_add(JOB_NAME))
                .is_ok_and(|name| &name == b"Render\0")
        })?;
        let view = game.int(render.wrapping_add(JOB_VIEW))?;
        game.int(view.wrapping_add(VIEW_FRAMES))
    }
}

pub fn games() -> Vec<u32> {
    let mut found = Vec::new();
    let mut window = null_mut();
    loop {
        window = unsafe { FindWindowExW(null_mut(), window, null(), w!("Roblox")) };
        if window.is_null() {
            return found;
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        if !found.contains(&pid) && is_nimbus(pid) {
            found.push(pid);
        }
    }
}

fn is_nimbus(pid: u32) -> bool {
    let Ok(process) = Process::open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else {
        return false;
    };
    let mut path = [0; 1024];
    let mut len = path.len() as u32;
    unsafe { QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut len) };
    String::from_utf16_lossy(&path[..len as usize])
        .to_lowercase()
        .ends_with("\\nimbusplayer.exe")
}

fn scheduler(game: &Process, pid: u32) -> Option<u32> {
    let (base, size) = module(pid)?;
    let call = scan(size as usize, &CALL, |at, piece| {
        game.fill(base.wrapping_add(at as u32), piece).is_ok()
    })?;
    let next = base.wrapping_add(call as u32 + 8);
    let getter = next.wrapping_add(game.int(next - 4)?);
    let code: [u8; 0x100] = game.read(getter).ok()?;
    let load = only(matches(&code, &LOAD))?;
    game.int(int(&code[load + 1..]))
}

fn module(pid: u32) -> Option<(u32, u32)> {
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
        if list == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: MODULEENTRY32W = zeroed();
        entry.dwSize = size_of::<MODULEENTRY32W>() as u32;
        let found = Module32FirstW(list, &mut entry) != 0;
        CloseHandle(list);
        found.then_some((entry.modBaseAddr as usize as u32, entry.modBaseSize))
    }
}

fn scan(
    size: usize,
    pattern: &[i16],
    mut read: impl FnMut(usize, &mut [u8]) -> bool,
) -> Option<usize> {
    const PIECE: usize = 0x10000;
    let overlap = pattern.len() - 1;
    let mut buffer = vec![0; overlap + PIECE];
    let mut found = None;
    for start in (0..size).step_by(PIECE) {
        buffer.copy_within(PIECE.., 0);
        let len = overlap + PIECE.min(size - start);
        if !read(start, &mut buffer[overlap..len]) {
            buffer[overlap..len].fill(0);
        }
        for at in matches(&buffer[..len], pattern) {
            if found.is_some() {
                return None;
            }
            found = (start + at).checked_sub(overlap);
        }
    }
    found
}

fn matches<'a>(data: &'a [u8], pattern: &'a [i16]) -> impl Iterator<Item = usize> + 'a {
    let end = (data.len() + 1).saturating_sub(pattern.len());
    (0..end).filter(move |at| {
        let mut pairs = data[*at..].iter().zip(pattern);
        pairs.all(|(byte, want)| *want == ANY || *byte as i16 == *want)
    })
}

fn delay_at(fields: &[u8]) -> Option<usize> {
    only((0..fields.len() - 7).step_by(4).filter(|at| {
        let bytes = fields[*at..at + 8].try_into().unwrap();
        to_fps(f64::from_le_bytes(bytes)).is_some()
    }))
}

fn to_fps(delay: f64) -> Option<u32> {
    let fps = (1.0 / delay).round();
    ((20.0..=UNLIMITED as f64).contains(&fps) && 1.0 / fps == delay).then_some(fps as u32)
}

fn only(mut found: impl Iterator<Item = usize>) -> Option<usize> {
    found.next().filter(|_| found.next().is_none())
}

fn int(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

struct Process(HANDLE);

impl Process {
    fn open(pid: u32, access: u32) -> Result<Process, Error> {
        let handle = unsafe { OpenProcess(access, 0, pid) };
        if handle.is_null() {
            return Err(Error::last());
        }
        Ok(Process(handle))
    }

    fn fill(&self, address: u32, buffer: &mut [u8]) -> Result<(), Error> {
        let (at, len) = (address as usize as *const c_void, buffer.len());
        let to = buffer.as_mut_ptr().cast();
        match unsafe { ReadProcessMemory(self.0, at, to, len, null_mut()) } {
            0 => Err(Error::NotFound),
            _ => Ok(()),
        }
    }

    fn read<const N: usize>(&self, address: u32) -> Result<[u8; N], Error> {
        let mut bytes = [0; N];
        self.fill(address, &mut bytes)?;
        Ok(bytes)
    }

    fn int(&self, address: u32) -> Option<u32> {
        self.read(address).ok().map(u32::from_le_bytes)
    }

    fn write(&self, address: u32, bytes: &[u8]) -> Result<(), Error> {
        let (at, from) = (address as usize as *const c_void, bytes.as_ptr().cast());
        match unsafe { WriteProcessMemory(self.0, at, from, bytes.len(), null_mut()) } {
            0 => Err(Error::last()),
            _ => Ok(()),
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATTERN: [i16; 3] = [1, ANY, 3];

    fn search(data: &[u8]) -> Option<usize> {
        scan(data.len(), &PATTERN, |at, piece| {
            piece.copy_from_slice(&data[at..at + piece.len()]);
            true
        })
    }

    fn fields(delays: &[(usize, f64)]) -> [u8; 0x100] {
        let mut data = [0; 0x100];
        for (at, delay) in delays {
            data[*at..at + 8].copy_from_slice(&delay.to_le_bytes());
        }
        data
    }

    #[test]
    fn single_match() {
        assert_eq!(search(&[0, 1, 9, 3, 0]), Some(1));
        assert_eq!(search(&[1, 9, 3]), Some(0));
        assert_eq!(search(&[1, 9, 4, 0]), None);
        assert_eq!(search(&[1, 9, 3, 1, 9, 3]), None);
        assert_eq!(search(&[1]), None);
        assert_eq!(search(&[]), None);
    }

    #[test]
    fn across_pieces() {
        for at in 0xFFFA..0x10006 {
            let mut data = vec![0; 0x20010];
            data[at..at + 3].copy_from_slice(&[1, 9, 3]);
            assert_eq!(search(&data), Some(at));
        }
    }

    #[test]
    fn unreadable() {
        let found = scan(0x20000, &PATTERN, |at, piece| {
            piece.fill((at == 0) as u8);
            piece[5..8].copy_from_slice(&[1, 9, 3]);
            at > 0
        });
        assert_eq!(found, Some(0x10005));
    }

    #[test]
    fn caps() {
        for fps in [30, 59, 60, 75, 144, 165, 240, 360, UNLIMITED] {
            assert_eq!(to_fps(1.0 / fps as f64), Some(fps));
        }
        for delay in [0.0, 0.0167, -1.0 / 60.0, 1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(to_fps(delay), None);
        }
        assert_eq!(delay_at(&fields(&[(0xF8, 1.0 / 60.0)])), Some(0xF8));
        assert_eq!(delay_at(&fields(&[])), None);
        let two = fields(&[(0x10, 1.0 / 60.0), (0x40, 1.0 / 240.0)]);
        assert_eq!(delay_at(&two), None);
    }
}
