//! Cursor files, still (`.cur`) and moving (`.ani`): giving them another colour, and what is in them.
use crate::color::Color;

/// Setting: the cursor in the accent colour. Empty leaves it to Windows; anything else names a set of cursors.
pub const ACCENT: &str = "accent";

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// Where the pictures of a still cursor are: width, hot spot, place, length.
fn pictures(b: &[u8]) -> Vec<(usize, [u8; 4], usize, usize)> {
    let entry = |i: usize| {
        let e = 6 + 16 * i;
        let width = match *b.get(e)? {
            0 => 256,
            w => w as usize,
        };
        let (len, at) = (u32_at(b, e + 8)?, u32_at(b, e + 12)?);
        b.get(at..at.checked_add(len)?)?;
        Some((width, b[e + 4..e + 8].try_into().ok()?, at, len))
    };
    if u16_at(b, 2) != Some(2) {
        return vec![];
    }
    (0..u16_at(b, 4).unwrap_or(0)).filter_map(entry).collect()
}

fn tint_still(b: &mut [u8], c: Color) {
    for (_, _, at, len) in pictures(b) {
        let p = &mut b[at..at + len];
        // Only plain pictures with 32 bits for each point have shades to colour.
        let (Some(head), Some(w), Some(h), Some(32), Some(0)) = (u32_at(p, 0), u32_at(p, 4), u32_at(p, 8), u16_at(p, 14), u32_at(p, 16)) else { continue };
        // The height counts the mask below the picture too.
        let end = w.checked_mul(h / 2).and_then(|n| n.checked_mul(4)?.checked_add(head));
        let Some(points) = end.and_then(|e| p.get_mut(head..e)) else { continue };
        for q in points.as_chunks_mut::<4>().0 {
            // Lightness, so that a white line on a red sign can still be told from it.
            let light = (q[0].max(q[1]).max(q[2]) as f32 + q[0].min(q[1]).min(q[2]) as f32) / 2.0;
            for (v, to) in q.iter_mut().zip([c.b, c.g, c.r]) {
                *v = (light * to).round() as u8;
            }
        }
    }
}

/// What is white takes the colour, what is black stays, and the shades between follow.
pub fn tint(b: &mut [u8], c: Color) {
    if !moves(b) {
        return tint_still(b, c);
    }
    // Chunks: a name, a length, that many bytes, padded to an even number. Lists hold more of them.
    let mut at = 12;
    while let Some(len) = u32_at(b, at + 4) {
        let from = at + 8;
        if &b[at..at + 4] == b"LIST" {
            at = from + 4;
            continue;
        }
        let Some(end) = from.checked_add(len).filter(|e| *e <= b.len()) else { return };
        if &b[at..at + 4] == b"icon" {
            tint_still(&mut b[from..end], c);
        }
        at = end + len % 2;
    }
}

pub fn moves(b: &[u8]) -> bool {
    b.starts_with(b"RIFF")
}

/// The picture for a size, with its hot spot in front, as Windows keeps them in programs. One that has to shrink looks
/// better than one that has to grow.
pub fn picture(b: &[u8], size: u32) -> Option<Vec<u8>> {
    let all = pictures(b);
    let fits = all.iter().filter(|p| p.0 >= size as usize).min_by_key(|p| p.0);
    let (_, spot, at, len) = fits.or(all.iter().max_by_key(|p| p.0))?;
    Some([&spot[..], &b[*at..at + len]].concat())
}

/// The two cursors Windows only has as an inverted drawing, which has no colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lines {
    Text,
    Cross,
}
/// Such a cursor in a colour, with a dark edge so that it shows on anything. In the same form as `picture`.
pub fn lines(what: Lines, size: u32, c: Color) -> Vec<u8> {
    let size = size.clamp(16, 256) as i32;
    // The width of the edge; lines are twice as wide.
    let u = (size as f32 / 32.0).round().max(1.0) as i32;
    let m = size / 2;
    // Left, top, right, bottom, from the middle.
    let parts: &[[i32; 4]] = match what {
        Lines::Text => &[[-1, -8, 1, 8], [-4, -9, -1, -7], [1, -9, 4, -7], [-4, 7, -1, 9], [1, 7, 4, 9]],
        Lines::Cross => &[[-1, -11, 1, 11], [-11, -1, 11, 1]],
    };
    let within = |x: i32, y: i32, edge: i32| parts.iter().any(|p| x >= (p[0] - edge) * u && y >= (p[1] - edge) * u && x < (p[2] + edge) * u && y < (p[3] + edge) * u);
    let mut out = vec![];
    for v in [m as u16, m as u16] {
        out.extend(v.to_le_bytes());
    }
    for v in [40, size, size * 2] {
        out.extend(v.to_le_bytes());
    }
    out.extend([1, 0, 32, 0]);
    out.extend([0; 24]);
    let byte = |v: f32| (v * 255.0).round() as u8;
    // From the bottom up.
    for y in (0..size).rev() {
        for x in 0..size {
            out.extend(match (within(x - m, y - m, 0), within(x - m, y - m, 1)) {
                (true, _) => [byte(c.b), byte(c.g), byte(c.r), 255],
                (_, true) => [0, 0, 0, 190],
                _ => [0; 4],
            });
        }
    }
    // The mask, one bit for each point, is not needed next to transparency.
    out.resize(out.len() + ((size + 31) / 32 * 4 * size) as usize, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::rgb;

    /// One picture of two points above each other: white, then half black.
    fn still(width: u8, bits: u8) -> Vec<u8> {
        let mut v = vec![0, 0, 2, 0, 1, 0, width, 1, 0, 0, 3, 0, 4, 0];
        v.extend(56u32.to_le_bytes());
        v.extend(22u32.to_le_bytes());
        v.extend(40u32.to_le_bytes());
        v.extend(1u32.to_le_bytes());
        v.extend(4u32.to_le_bytes());
        v.extend([1, 0, bits, 0]);
        v.extend([0; 24]);
        v.extend([255, 255, 255, 255, 0, 0, 0, 128]);
        v.extend([9; 8]);
        v
    }

    #[test]
    fn white_takes_the_colour_and_black_stays() {
        let mut v = still(32, 32);
        tint(&mut v, rgb(0x9659d5));
        assert_eq!(v[62..70], [0xd5, 0x59, 0x96, 255, 0, 0, 0, 128]);
        assert_eq!(v[70..], [9; 8]);
    }
    #[test]
    fn pictures_without_shades_are_left_alone() {
        let mut v = still(32, 1);
        tint(&mut v, rgb(0x9659d5));
        assert_eq!(v, still(32, 1));
    }
    #[test]
    fn every_frame_of_a_moving_cursor_is_coloured() {
        let one = still(32, 32);
        let mut v = b"RIFF\0\0\0\0ACONLIST\0\0\0\0fram".to_vec();
        for _ in 0..2 {
            v.extend(b"icon");
            v.extend((one.len() as u32).to_le_bytes());
            v.extend(&one);
        }
        tint(&mut v, rgb(0x9659d5));
        let first = 24 + 8 + 62;
        for at in [first, first + 8 + one.len()] {
            assert_eq!(v[at..at + 4], [0xd5, 0x59, 0x96, 255]);
        }
    }
    #[test]
    fn the_picture_is_the_next_larger_one() {
        let p = picture(&still(48, 32), 32).unwrap();
        assert_eq!((p.len(), &p[..5]), (60, &[3, 0, 4, 0, 40][..]));
        assert!(picture(&still(48, 32), 64).is_some());
    }
    #[test]
    fn lines_have_the_colour_and_a_dark_edge() {
        for size in [32, 48, 64] {
            for what in [Lines::Text, Lines::Cross] {
                let v = lines(what, size, rgb(0x9659d5));
                let n = size as usize;
                assert_eq!(v.len(), 44 + n * n * 4 + n.div_ceil(32) * 4 * n);
                let at = |x: usize, y: usize| &v[44 + ((n - 1 - y) * n + x) * 4..][..4];
                let (m, u) = (n / 2, (n as f32 / 32.0).round() as usize);
                assert_eq!(at(m, m), [0xd5, 0x59, 0x96, 255]);
                assert_eq!(at(m + u, m + 3 * u), [0, 0, 0, 190]);
                assert_eq!(at(0, 0), [0; 4]);
            }
        }
    }
    #[test]
    fn broken_files_do_no_harm() {
        for v in [still(32, 32), [&b"RIFF\0\0\0\0ACONicon\xff\xff\xff\xff"[..], &still(32, 32)].concat()] {
            for n in 0..v.len() {
                let mut cut = v[..n].to_vec();
                tint(&mut cut, rgb(0xffffff));
                let _ = picture(&cut, 32);
                let mut odd = v.clone();
                odd[n] = 255;
                tint(&mut odd, rgb(0));
                let _ = picture(&odd, 32);
            }
        }
    }
}
