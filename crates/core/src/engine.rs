//! What Wallpaper Engine writes down about the wallpapers it shows.
use serde_json::Value;

/// The file it shows on a monitor, out of its `config.json`. The settings are kept by user; a monitor it
/// does not list shows what the first one does.
pub fn shown(config: &str, user: &str, monitor: usize) -> Option<String> {
    let v: Value = serde_json::from_str(config).ok()?;
    let all = v.as_object()?;
    let on = |u: &Value| u.pointer("/general/wallpaperconfig/selectedwallpapers").and_then(Value::as_object).cloned();
    let mine = all.iter().find(|(k, _)| k.eq_ignore_ascii_case(user)).and_then(|(_, u)| on(u)).or_else(|| all.values().find_map(on))?;
    let file = |n: usize| mine.get(&format!("Monitor{n}"))?.get("file")?.as_str().filter(|f| !f.is_empty()).map(String::from);
    file(monitor).or_else(|| file(0))
}

/// The name of the preview next to a `project.json`. Projects come from strangers, so it has to be a plain name.
pub fn preview(project: &str) -> Option<String> {
    let v: Value = serde_json::from_str(project).ok()?;
    let name = v.get("preview")?.as_str()?;
    (!name.is_empty() && !name.contains(['/', '\\', ':']) && name != "..").then(|| name.to_string())
}

/// Whether Windows can show a frame of it.
pub fn is_video(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, e)| ["mp4", "webm", "avi", "m4v", "mov", "wmv", "mkv"].contains(&e.to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const CONFIG: &str = r#"{"?installdirectory":"C:/we","Ola":{"general":{"wallpaperconfig":{"layout":0,"selectedwallpapers":{
        "Monitor0":{"file":"C:/w/1/Snow.mp4"},"Monitor1":{"file":"C:/w/2/scene.json"}}}}}}"#;
    #[test]
    fn finds_the_wallpaper_of_a_monitor() {
        assert_eq!(shown(CONFIG, "ola", 0).as_deref(), Some("C:/w/1/Snow.mp4"));
        assert_eq!(shown(CONFIG, "ola", 1).as_deref(), Some("C:/w/2/scene.json"));
        assert_eq!(shown(CONFIG, "ola", 5).as_deref(), Some("C:/w/1/Snow.mp4"));
        assert_eq!(shown(CONFIG, "someone else", 0).as_deref(), Some("C:/w/1/Snow.mp4"));
        assert_eq!(shown("{}", "ola", 0), None);
        assert_eq!(shown("not json", "ola", 0), None);
    }
    #[test]
    fn a_preview_stays_in_its_folder() {
        assert_eq!(preview(r#"{"preview":"preview.gif"}"#).as_deref(), Some("preview.gif"));
        for p in [r#"{"preview":"..\\..\\x.png"}"#, r#"{"preview":"//host/x.png"}"#, r#"{"preview":"C:x.png"}"#, r#"{"preview":""}"#, "{}"] {
            assert_eq!(preview(p), None, "{p}");
        }
    }
    #[test]
    fn only_videos_have_frames() {
        assert!(is_video("a/Snow.MP4") && !is_video("a/scene.json") && !is_video("mp4"));
    }
}
