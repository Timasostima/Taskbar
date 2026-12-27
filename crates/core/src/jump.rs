//! Typing the beginning of a name to get to it in a list.

/// Which of `names` the letters typed in one go lead to. `now` is where one already is: more letters may leave it
/// there, but a single one, or the same one again, goes on to the next.
pub fn to<S: AsRef<str>>(names: &[S], now: Option<usize>, typed: &str) -> Option<usize> {
    let typed = typed.to_lowercase();
    let first = typed.chars().next()?;
    let find = |what: &str, from: usize| (0..names.len()).map(|i| (from + i) % names.len()).find(|i| names[*i].as_ref().to_lowercase().starts_with(what));
    let next = now.map_or(0, |n| n + 1);
    if typed.chars().count() > 1 {
        let same = typed.chars().all(|c| c == first).then(|| find(first.encode_utf8(&mut [0; 4]), next)).flatten();
        return find(&typed, now.unwrap_or(0)).or(same);
    }
    find(&typed, next)
}

#[cfg(test)]
mod tests {
    use super::*;
    const FONTS: [&str; 6] = ["Like Windows", "Arial", "Segoe Print", "Segoe UI", "Sitka", "Élan"];

    #[test]
    fn letters_lead_to_a_name() {
        assert_eq!(to(&FONTS, None, "s"), Some(2));
        assert_eq!(to(&FONTS, Some(2), "SI"), Some(4));
        assert_eq!(to(&FONTS, Some(2), "segoe u"), Some(3));
        assert_eq!(to(&FONTS, Some(3), "se"), Some(3));
        assert_eq!(to(&FONTS, None, "é"), Some(5));
        assert_eq!(to(&FONTS, None, "x"), None);
        assert_eq!(to(&FONTS, None, ""), None);
        assert_eq!(to::<&str>(&[], None, "a"), None);
    }
    #[test]
    fn the_same_letter_goes_on_and_starts_over() {
        assert_eq!(to(&FONTS, Some(2), "s"), Some(3));
        assert_eq!(to(&FONTS, Some(3), "ss"), Some(4));
        assert_eq!(to(&FONTS, Some(4), "sss"), Some(2));
    }
}
