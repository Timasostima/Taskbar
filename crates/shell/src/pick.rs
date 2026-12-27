//! Picking a file, the settings going to one and back, and picking a colour from the screen.
use crate::jobs::{Link, Msg};
use smooth_core::color::Color;
use smooth_core::config::Config;
use smooth_core::i18n::tr;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Blocks, so call it on its own thread.
pub fn file() -> Option<String> {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let name = HSTRING::from(tr("Picture"));
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: w!("*.png;*.ico;*.jpg;*.jpeg;*.webp;*.bmp") }]).ok()?;
        d.Show(None).ok()?;
        d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(smooth_platform::util::take)
    }
}

/// Whether one of the two windows for the settings is open. One is enough.
static ASKING: AtomicBool = AtomicBool::new(false);

fn kind<T>(f: impl FnOnce(&[COMDLG_FILTERSPEC]) -> T) -> T {
    let name = HSTRING::from(tr("Settings of Smooth"));
    f(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: w!("*.toml") }])
}
fn chosen(d: &IFileDialog) -> Option<std::path::PathBuf> {
    unsafe {
        d.Show(None).ok()?;
        d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(|p| smooth_platform::util::take(p).into())
    }
}
fn ask(link: &Link, name: &str, f: impl FnOnce() -> Option<Msg> + Send + 'static) {
    if ASKING.swap(true, SeqCst) {
        return;
    }
    let link = link.clone();
    smooth_platform::util::thread(name, move || {
        unsafe {
            CoUninitialize();
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let m = f();
        ASKING.store(false, SeqCst);
        if let Some(m) = m {
            link.send(m);
        }
    });
}
/// Write the settings to a file the user chooses.
pub fn export(link: &Link, text: String) {
    ask(link, "export", move || {
        let d: IFileSaveDialog = unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL).ok()? };
        unsafe {
            kind(|k| d.SetFileTypes(k)).ok()?;
            d.SetDefaultExtension(w!("toml")).ok()?;
            d.SetFileName(w!("Smooth.toml")).ok()?;
        }
        let path = chosen(&d.cast().ok()?)?;
        let ok = std::fs::write(&path, text).is_ok();
        Some(Msg::Exported(ok.then(|| path.file_name().unwrap_or_default().to_string_lossy().into_owned())))
    });
}
/// Read the settings from a file the user chooses.
pub fn import(link: &Link) {
    ask(link, "import", || {
        let d: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()? };
        kind(|k| unsafe { d.SetFileTypes(k) }).ok()?;
        let path = chosen(&d.cast().ok()?)?;
        // Settings are a few kilobytes; what is much larger is something else.
        let small = std::fs::metadata(&path).is_ok_and(|m| m.len() < 4 << 20);
        let text = if small { std::fs::read_to_string(&path).ok() } else { None };
        Some(Msg::Imported(text.and_then(|t| Config::import(&t)).map(Box::new)))
    });
}

/// Where the pointer is while a colour is being picked: x above, y below.
static AT: AtomicI64 = AtomicI64::new(0);
static STATE: AtomicU8 = AtomicU8::new(IDLE);
const IDLE: u8 = 0;
const LOOKING: u8 = 1;
const TAKEN: u8 = 2;
const DROPPED: u8 = 3;

fn under(x: i32, y: i32) -> Color {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        smooth_core::color::rgb((c & 0xff) << 16 | (c & 0xff00) | (c >> 16 & 0xff))
    }
}
fn finish(state: u8) -> LRESULT {
    STATE.store(state, SeqCst);
    unsafe { PostQuitMessage(0) };
    LRESULT(1)
}
// Reading a pixel can take a whole frame, and every movement of the mouse waits for this
// function. So it only writes down where the pointer is.
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && STATE.load(SeqCst) == LOOKING {
            let p = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
            AT.store((p.x as i64) << 32 | p.y as u32 as i64, SeqCst);
            match w.0 as u32 {
                // Both the press and the release are ours, so nothing under the pointer is clicked.
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => return LRESULT(1),
                WM_LBUTTONUP => return finish(TAKEN),
                WM_RBUTTONUP => return finish(DROPPED),
                _ => {}
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
unsafe extern "system" fn keys(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && (*(l.0 as *const KBDLLHOOKSTRUCT)).vkCode == VK_ESCAPE.0 as u32 {
            return finish(DROPPED);
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Follow the pointer until a click, Esc or the right button.
pub fn colour(link: &Link) {
    if STATE.compare_exchange(IDLE, LOOKING, SeqCst, SeqCst).is_err() {
        return;
    }
    let (x, y) = smooth_platform::util::cursor();
    AT.store((x as i64) << 32 | y as u32 as i64, SeqCst);
    smooth_platform::util::thread("colour hook", || unsafe {
        let hooks = [SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0), SetWindowsHookExW(WH_KEYBOARD_LL, Some(keys), None, 0)];
        if hooks.iter().all(|h| h.is_ok()) {
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        } else {
            STATE.store(DROPPED, SeqCst);
        }
        for h in hooks.into_iter().flatten() {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    let link = link.clone();
    smooth_platform::util::thread("colour", move || {
        let mut last = None;
        loop {
            let state = STATE.load(SeqCst);
            let at = AT.load(SeqCst);
            let (x, y) = ((at >> 32) as i32, at as i32);
            if state == DROPPED {
                link.send(Msg::Picked(None));
                break;
            }
            // What is under a resting pointer may change as well.
            let now = (under(x, y), x, y, state == TAKEN);
            if last != Some(now) {
                last = Some(now);
                link.send(Msg::Picked(last));
            }
            if state == TAKEN {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        STATE.store(IDLE, SeqCst);
    });
}
