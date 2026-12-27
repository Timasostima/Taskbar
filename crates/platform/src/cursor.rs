//! The cursor of the whole desktop, while this runs.
//!
//! What was chosen in Windows is never overwritten, so it is enough to have Windows read it again. A file says
//! that this is due: on exit, by the guard process, or on the next start.
use crate::util;
use smooth_core::color::Color;
use smooth_core::cursor::{lines, moves, picture, tint, Lines};
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const SCHEMES: [(HKEY, &str); 2] = [(HKEY_CURRENT_USER, r"Control Panel\Cursors\Schemes"), (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Control Panel\Cursors\Schemes")];
/// The set that is coloured. Its cursors are white, so they take any colour.
const WHITE: &str = "Windows Aero";
/// The cursors in the order in which a set lists its files.
const ORDER: [u32; 17] = [32512, 32651, 32650, 32514, 32515, 32513, 32631, 32648, 32645, 32644, 32642, 32643, 32646, 32516, 32649, 32671, 32672];

fn note() -> PathBuf {
    util::data_dir().join("cursor.txt")
}

fn files(scheme: &str) -> Vec<String> {
    let list = SCHEMES.iter().find_map(|(root, path)| util::reg_text(*root, path, scheme));
    list.map_or(vec![], |l| l.split(',').take(ORDER.len()).map(|f| f.trim().to_string()).collect())
}

/// The sets of cursors that are installed, those the user added first.
pub fn schemes() -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (root, path) in SCHEMES {
        let mut some: Vec<String> = util::reg_names(root, path);
        some.retain(|n| !n.is_empty() && !out.contains(n) && files(n).first().is_some_and(|f| std::path::Path::new(f).is_file()));
        some.sort_by_key(|n| n.to_lowercase());
        out.extend(some);
    }
    out
}

/// How large Windows draws cursors, in pixels of the main screen.
fn size() -> i32 {
    let base = util::reg_u32(HKEY_CURRENT_USER, r"Control Panel\Cursors", "CursorBaseSize").unwrap_or(32).clamp(16, 256);
    let scale = util::monitors().iter().find(|m| m.primary).map_or(1.0, |m| m.scale);
    (base as f32 * scale).round() as i32
}

fn load(file: &str, color: Option<Color>, size: i32) -> Option<HCURSOR> {
    unsafe {
        let Some(c) = color else {
            return LoadImageW(None, &HSTRING::from(file), IMAGE_CURSOR, size, size, LR_LOADFROMFILE).ok().map(|h| HCURSOR(h.0));
        };
        let mut b = std::fs::read(file).ok()?;
        tint(&mut b, c);
        make(&if moves(&b) { b } else { picture(&b, size as u32)? }, size)
    }
}
fn make(b: &[u8], size: i32) -> Option<HCURSOR> {
    unsafe { CreateIconFromResourceEx(b, false, 0x30000, size, size, LR_DEFAULTCOLOR).ok().map(|h| HCURSOR(h.0)) }
}

/// Show this set of cursors, or the white one in a colour. Those a set leaves out stay as they are in Windows.
/// Returns how many there were.
pub fn set(scheme: &str, color: Option<Color>) -> usize {
    // From whatever was shown before to a clean start.
    read_again();
    let _ = std::fs::write(note(), "");
    let size = size();
    let all = files(if color.is_some() { WHITE } else { scheme });
    let show = |c: Option<HCURSOR>, id| c.is_some_and(|c| unsafe { SetSystemCursor(c, SYSTEM_CURSOR_ID(id)).is_ok() });
    let drawn = color.into_iter().flat_map(|c| [(Lines::Text, OCR_IBEAM), (Lines::Cross, OCR_CROSS)].map(|(l, id)| show(make(&lines(l, size as u32, c), size), id.0)));
    all.iter().zip(ORDER).map(|(file, id)| !file.is_empty() && show(load(file, color, size), id)).chain(drawn).filter(|ok| *ok).count()
}

fn read_again() {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, Default::default());
    }
}
/// Back to the cursors chosen in Windows. Safe to call at any time, from any process.
pub fn restore() {
    if std::fs::remove_file(note()).is_ok() {
        read_again();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_white_set_can_be_coloured() {
        let all = files(WHITE);
        assert!(schemes().iter().any(|s| s == WHITE));
        assert_eq!(all.len(), ORDER.len());
        for f in all.iter().filter(|f| !f.is_empty()) {
            for size in [32, 48] {
                let c = load(f, Some(smooth_core::color::rgb(0x9659d5)), size).unwrap_or_else(|| panic!("{f} at {size}"));
                unsafe { DestroyCursor(c).unwrap() };
            }
        }
    }
}
