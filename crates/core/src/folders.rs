//! The folders in the list of all apps: what comes with Windows, what belongs to the hardware, and what programs are written with.
//! They belong to the user, who can rename, arrange and delete them, and make others.
use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    System,
    Drivers,
    Coding,
}
impl Folder {
    pub const ALL: [Folder; 3] = [Folder::System, Folder::Drivers, Folder::Coding];
    pub fn key(self) -> &'static str {
        match self {
            Folder::System => "#system",
            Folder::Drivers => "#drivers",
            Folder::Coding => "#coding",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Folder::System => tr("System apps"),
            Folder::Drivers => tr("Drivers & tools"),
            Folder::Coding => tr("Coding"),
        }
    }
    fn with(key: &str) -> Option<Folder> {
        Folder::ALL.into_iter().find(|f| f.key() == key)
    }
}

/// What can be dragged in Start, by its id or key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tile {
    App(String),
    Folder(String),
    /// An app where it is pinned.
    Pin(String),
}
/// Where it can be let go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Among the apps that are in no folder.
    Out,
    Into(String),
    /// On another app: the two get a folder of their own.
    With(String),
    /// Among the pinned apps, before the one with that number.
    Pin(usize),
}

/// In no folder, although there is one it would belong in.
const NOWHERE: &str = "#none";
/// How long the name of a folder can be.
const LONGEST: usize = 40;

/// The folders, all of which are the user's to change. Each has a key: its name, or `#system`, `#drivers` and `#coding` for the three that are
/// there from the start and collect apps by themselves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folders {
    /// The keys of the folders, in their order.
    pub order: Vec<String>,
    /// Other names for the three.
    pub names: BTreeMap<String, String>,
    /// The apps that were moved: the key of a folder, or `#none`.
    pub apps: BTreeMap<String, String>,
    /// How folders of the user were kept before.
    #[serde(skip_serializing)]
    own: Vec<String>,
}
impl Default for Folders {
    fn default() -> Self {
        Folders { order: Folder::ALL.map(|f| f.key().to_string()).to_vec(), names: BTreeMap::new(), apps: BTreeMap::new(), own: vec![] }
    }
}
fn clean(name: &str) -> String {
    name.trim().trim_start_matches('#').trim_start().chars().take(LONGEST).collect::<String>().trim_end().to_string()
}
impl Folders {
    pub fn has(&self, key: &str) -> bool {
        self.order.iter().any(|o| o == key)
    }
    pub fn name<'a>(&'a self, key: &'a str) -> &'a str {
        match (self.names.get(key), Folder::with(key)) {
            (Some(n), _) => n,
            (None, Some(f)) => f.name(),
            (None, None) => key,
        }
    }
    /// The folder an app is in. `usual` is where it belongs as long as nobody has moved it.
    pub fn of(&self, id: &str, usual: Option<Folder>) -> Option<&str> {
        let find = |key: &str| self.order.iter().find(|o| *o == key).map(String::as_str);
        match self.apps.get(id).map(String::as_str) {
            Some(NOWHERE) => None,
            moved => moved.and_then(find).or_else(|| find(usual?.key())),
        }
    }
    pub fn put(&mut self, id: &str, usual: Option<Folder>, to: Option<&str>) {
        self.apps.remove(id);
        if self.of(id, usual) != to {
            self.apps.insert(id.into(), to.unwrap_or(NOWHERE).into());
        }
    }
    fn taken(&self, name: &str) -> bool {
        self.order.iter().any(|o| o == name || self.name(o) == name)
    }
    /// Make a folder. Returns its key, which is its name; that has a number when there already is one like it.
    pub fn add(&mut self, name: &str) -> String {
        let name = clean(name);
        let mut free = name.clone();
        for n in 2.. {
            if !free.is_empty() && !self.taken(&free) {
                break;
            }
            free = format!("{name} {n}").trim_start().to_string();
        }
        self.order.push(free.clone());
        free
    }
    /// Returns the key it has now, or nothing if it keeps the old name.
    pub fn rename(&mut self, key: &str, new: &str) -> Option<String> {
        let new = clean(new);
        if new.is_empty() || self.taken(&new) || !self.has(key) {
            return None;
        }
        if let Some(f) = Folder::with(key) {
            self.names.remove(key);
            if f.name() != new {
                self.names.insert(key.into(), new);
            }
            return Some(key.into());
        }
        for v in self.order.iter_mut().chain(self.apps.values_mut()).filter(|v| *v == key) {
            v.clone_from(&new);
        }
        Some(new)
    }
    /// The apps in it go back to where they belong; those of the three, into the list.
    pub fn remove(&mut self, key: &str) {
        self.order.retain(|o| o != key);
        self.names.remove(key);
        self.apps.retain(|_, v| v != key);
    }
    /// Is one of the three gone?
    pub fn missing(&self) -> bool {
        Folder::ALL.iter().any(|f| !self.has(f.key()))
    }
    pub fn restore(&mut self) {
        for f in Folder::ALL {
            if !self.has(f.key()) {
                self.order.push(f.key().into());
            }
        }
    }
    /// Put a folder where another one is; that one and those between them move up.
    pub fn shift(&mut self, key: &str, to: &str) {
        let at = |k: &str| self.order.iter().position(|o| o == k);
        if let (Some(a), Some(b)) = (at(key), at(to)) {
            crate::layout::move_item(&mut self.order, a, b);
        }
    }
    /// Would letting go of it there change anything? `now` is the folder an app is in.
    pub fn welcomes(tile: &Tile, now: Option<&str>, to: &Goal) -> bool {
        match (tile, to) {
            (Tile::App(_), Goal::Out) => now.is_some(),
            (Tile::App(_), Goal::Into(k)) => now != Some(k),
            (Tile::App(id), Goal::With(other)) => id != other,
            (Tile::Folder(key), Goal::Into(k)) => key != k,
            (Tile::App(_) | Tile::Pin(_), Goal::Pin(_)) => true,
            (Tile::Folder(_) | Tile::Pin(_), _) => false,
        }
    }
    /// Take over what an older version wrote, and correct what was written by hand.
    pub fn repair(&mut self) {
        self.order.append(&mut self.own);
        let mut seen = std::collections::HashSet::new();
        self.order.retain(|o| (Folder::with(o).is_some() || clean(o) == *o && !o.is_empty()) && seen.insert(o.clone()));
        self.names.retain(|k, n| Folder::with(k).is_some() && clean(n) == *n && !n.is_empty());
    }
}

/// The pinned apps with `id` put before number `at`, be it new or already one of them. None if that changes nothing.
pub fn pin_at(pins: &[String], id: &str, at: usize) -> Option<Vec<String>> {
    let at = at.min(pins.len());
    let before = pins[..at].iter().filter(|p| *p != id).count();
    let mut v: Vec<String> = pins.iter().filter(|p| *p != id).cloned().collect();
    v.insert(before, id.into());
    (v != pins).then_some(v)
}

/// Packages that come with Windows, without their publisher. Bigger programs that merely come along, such as Xbox and
/// Clipchamp, are not among them.
const PACKAGES: &[&str] = &[
    "windows.immersivecontrolpanel",
    "microsoftwindows.client.cbs",
    "microsoft.bingweather",
    "microsoft.gethelp",
    "microsoft.microsoftstickynotes",
    "microsoft.paint",
    "microsoft.powerautomatedesktop",
    "microsoft.screensketch",
    "microsoft.sechealthui",
    "microsoft.windows.photos",
    "microsoft.windowsalarms",
    "microsoft.windowscalculator",
    "microsoft.windowscamera",
    "microsoft.windowsnotepad",
    "microsoft.windowssoundrecorder",
    "microsoft.windowsstore",
    "microsoft.windowsterminal",
    "microsoft.xboxgamingoverlay",
    "microsoft.yourphone",
    "microsoft.zunemusic",
    "microsoftcorporationii.quickassist",
];
/// Programs of Windows that others start with arguments of their own.
const HOSTS: &[&str] = &["cmd.exe", "powershell.exe", "explorer.exe", "control.exe", "msiexec.exe", "rundll32.exe", "hh.exe", "wscript.exe", "cscript.exe", "mshta.exe"];
/// Who makes hardware, as a whole word in a name or as the folder in Program Files.
const MAKERS: &[&str] = &[
    "nvidia",
    "intel",
    "amd",
    "realtek",
    "synaptics",
    "dolby",
    "wacom",
    "huion",
    "lenovo",
    "asus",
    "acer",
    "dell",
    "hp",
    "msi",
    "gigabyte",
    "aula",
    "logitech",
    "logi",
    "razer",
    "corsair",
    "steelseries",
    "hyperx",
    "elgato",
    "roccat",
    "glorious",
];

/// The folders tools for programmers are installed in, right below Program Files or the user's own programs.
const TOOLS: &[&str] = &[
    "android",
    "android studio",
    "arduino",
    "arduino ide",
    "cmake",
    "cursor",
    "dbeaver",
    "docker",
    "dotnet",
    "eclipse",
    "fork",
    "git",
    "github cli",
    "githubdesktop",
    "gitkraken",
    "go",
    "godot",
    "heidisql",
    "insomnia",
    "jetbrains",
    "mongodb",
    "neovim",
    "nodejs",
    "notepad++",
    "postgresql",
    "postman",
    "putty",
    "sourcetree",
    "sublime merge",
    "sublime text",
    "tortoisegit",
    "unity",
    "unity hub",
    "vim",
    "windows kits",
    "windsurf",
    "winscp",
    "wsl",
    "zed",
];
/// The same, for those with a version in the name of the folder.
const VERSIONED: &[&str] = &["python", "microsoft visual studio", "microsoft vs code", "intellij", "pycharm", "webstorm", "phpstorm", "rider ", "clion", "goland", "rubymine", "rustrover", "datagrip"];
/// Shortcuts to a console set up for one of them only have it in the name.
const CONSOLES: &[&str] = &["node.js", " for vs 20", "visual studio", "debuggable package manager", "application verifier"];
/// Packages from the Store, by how they begin.
const CODING_PACKAGES: &[&str] =
    &["microsoft.windows.devhome", "microsoft.visualstudiocode", "pythonsoftwarefoundation.python", "canonicalgrouplimited.", "thedebianproject.", "kalilinux.", "jetbrains."];

fn coding(id: &str, name: &str, target: &str) -> bool {
    let place = [r":\program files (x86)\", r":\program files\", r"\appdata\local\programs\", r"\appdata\local\"].iter().find_map(|p| target.split_once(p)).and_then(|(_, p)| p.split('\\').next());
    place.is_some_and(|p| TOOLS.contains(&p) || VERSIONED.iter().any(|v| p.starts_with(v)))
        || CONSOLES.iter().any(|c| name.contains(c))
        || id == "microsoft.wsl"
        || id.contains('!') && CODING_PACKAGES.iter().any(|p| id.starts_with(p))
}

/// Windows lists these on every computer, but they start only on a Copilot+ PC and say so in a message otherwise.
pub fn unavailable(id: &str) -> bool {
    id.to_lowercase().starts_with("microsoftwindows.client.coreai_")
}

/// The folder an app belongs in. `target` is the program behind its shortcut, `args` whether the shortcut has arguments,
/// `windows` the folder of Windows.
pub fn folder(id: &str, name: &str, target: &str, args: bool, windows: &str) -> Option<Folder> {
    let (id, name, target) = (id.to_lowercase(), name.to_lowercase(), target.to_lowercase());
    if id.starts_with("steam:") {
        return None;
    }
    let has_maker = |t: &str| t.split(|c: char| !c.is_alphanumeric()).any(|w| MAKERS.contains(&w));
    // Only the first folder: further down, or in the folder of a user, the same words mean something else.
    let place = target.split_once(r":\program files").and_then(|(_, p)| p.trim_start_matches(" (x86)").strip_prefix('\\')).and_then(|p| p.split('\\').next());
    if has_maker(&name) || place.is_some_and(has_maker) {
        return Some(Folder::Drivers);
    }
    if coding(&id, &name, &target) {
        return Some(Folder::Coding);
    }
    if let Some((package, _)) = id.split_once('!') {
        let package = package.rsplit_once('_').map_or(package, |p| p.0);
        return PACKAGES.contains(&package).then_some(Folder::System);
    }
    // The parts of the shell, such as the Control Panel.
    if id.starts_with("microsoft.windows.") {
        return Some(Folder::System);
    }
    let windows = windows.trim_end_matches('\\').to_lowercase();
    let inside = !windows.is_empty() && target.starts_with(&format!("{windows}\\"));
    let host = args && HOSTS.contains(&target.rsplit('\\').next().unwrap_or_default());
    (inside && !host).then_some(Folder::System)
}

#[cfg(test)]
mod tests {
    use super::*;
    const WIN: &str = r"C:\WINDOWS";

    #[test]
    fn apps_move_between_folders() {
        let mut f = Folders::default();
        let sys = Some(Folder::System);
        assert_eq!(f.of("a", sys), Some("#system"));
        assert_eq!((f.add("Games"), f.add(" Games "), f.add("#")), ("Games".into(), "Games 2".into(), "2".into()));
        f.put("a", sys, Some("Games"));
        f.put("b", None, Some("#coding"));
        f.put("c", sys, None);
        assert_eq!((f.of("a", sys), f.of("b", None), f.of("c", sys)), (Some("Games"), Some("#coding"), None));
        // Back where it belongs there is nothing to remember.
        f.put("c", sys, Some("#system"));
        assert!(!f.apps.contains_key("c"));
        assert_eq!(f.rename("Games", "Games 2"), None);
        assert_eq!(f.rename("Games", "  "), None);
        assert_eq!(f.rename("Games", "Play").as_deref(), Some("Play"));
        assert_eq!(f.of("a", sys), Some("Play"));
        f.remove("Play");
        assert_eq!(f.of("a", sys), Some("#system"));
    }
    #[test]
    fn the_first_three_can_change_too() {
        let mut f = Folders::default();
        let sys = Some(Folder::System);
        assert_eq!(f.rename("#system", "Coding"), None);
        assert_eq!(f.rename("#system", "Windows").as_deref(), Some("#system"));
        assert_eq!((f.name("#system"), f.of("a", sys)), ("Windows", Some("#system")));
        assert_eq!(f.add("Windows"), "Windows 2");
        f.rename("#system", "System apps");
        assert!(f.names.is_empty());
        f.shift("#coding", "#system");
        assert_eq!(f.order, ["#coding", "#system", "#drivers", "Windows 2"]);
        f.put("b", None, Some("#system"));
        f.remove("#system");
        assert_eq!((f.of("a", sys), f.of("b", None), f.missing()), (None, None, true));
        // An app of a folder that is gone can go anywhere, and out again without a trace.
        f.put("a", sys, Some("#coding"));
        assert_eq!(f.of("a", sys), Some("#coding"));
        f.put("a", sys, None);
        assert!(f.apps.is_empty());
        f.restore();
        assert_eq!((f.of("a", sys), f.missing()), (Some("#system"), false));
    }
    #[test]
    fn pins_in_any_order() {
        let pins: Vec<String> = ["a", "b", "c"].map(String::from).into();
        let at = |id, i| pin_at(&pins, id, i).map(|v| v.concat());
        // Something new, also past the end.
        assert_eq!([0, 1, 3, 9].map(|i| at("x", i).unwrap()), ["xabc", "axbc", "abcx", "abcx"]);
        // One of them never appears twice, and on either side of itself it stays.
        assert_eq!([0, 1, 2, 3].map(|i| at("a", i)), [None, None, Some("bac".into()), Some("bca".into())]);
        assert_eq!([0, 1, 2, 3].map(|i| at("c", i)), [Some("cab".into()), Some("acb".into()), None, None]);
        assert_eq!(pin_at(&[], "x", 0), Some(vec!["x".into()]));
    }
    #[test]
    fn where_a_tile_can_go() {
        let (app, dir, pin) = (Tile::App("a".into()), Tile::Folder("X".into()), Tile::Pin("a".into()));
        let (into, with) = (|k: &str| Goal::Into(k.into()), |k: &str| Goal::With(k.into()));
        for (tile, now, to, yes) in [
            (&app, None, Goal::Out, false),
            (&app, Some("X"), Goal::Out, true),
            (&app, Some("X"), into("X"), false),
            (&app, Some("X"), into("Y"), true),
            (&app, None, with("a"), false),
            (&app, None, with("b"), true),
            (&dir, None, into("X"), false),
            (&dir, None, into("Y"), true),
            (&dir, None, with("a"), false),
            (&dir, None, Goal::Out, false),
            (&app, Some("X"), Goal::Pin(0), true),
            (&dir, None, Goal::Pin(0), false),
            (&pin, None, Goal::Pin(0), true),
            (&pin, None, into("X"), false),
            (&pin, None, with("b"), false),
            (&pin, Some("X"), Goal::Out, false),
        ] {
            assert_eq!(Folders::welcomes(tile, now, &to), yes, "{tile:?} {now:?} {to:?}");
        }
    }
    #[test]
    fn folders_written_by_hand_or_before() {
        let c = crate::config::Config::parse("[folders]\nown = [\"A\", \"A\", \"\", \"#none\", \" B\"]\n[folders.apps]\nx = \"Gone\"\ny = \"A\"\n");
        let f = &c.folders;
        assert_eq!(f.order, ["#system", "#drivers", "#coding", "A"]);
        assert_eq!((f.of("x", None), f.of("y", None)), (None, Some("A")));
        // Those that were deleted stay away.
        let c = crate::config::Config::parse("[folders]\norder = [\"#coding\", \"A\"]\n[folders.names]\n\"#coding\" = \"Work\"\nB = \"C\"\n");
        assert_eq!((c.folders.order.len(), c.folders.name("#coding"), c.folders.names.len()), (2, "Work", 1));
    }

    #[test]
    fn what_comes_with_windows() {
        for (id, name, target, args) in [
            ("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", "", false),
            ("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", "", false),
            ("MicrosoftWindows.Client.CBS_cw5n1h2txyewy!WindowsBackup", "Windows Backup", "", false),
            ("Microsoft.Windows.ControlPanel", "Control Panel", "::{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", false),
            ("Microsoft.Windows.AdministrativeTools", "Windows Tools", r"C:\WINDOWS\system32\control.exe", true),
            ("Microsoft.AutoGenerated.{923DD477}", "Task Manager", r"C:\Windows\system32\taskmgr.exe", true),
            (r"{1AC14E77}\cmd.exe", "Command Prompt", r"C:\WINDOWS\system32\cmd.exe", false),
            ("{1AC14E77}", "Windows PowerShell", r"C:\WINDOWS\system32\WindowsPowerShell\v1.0\powershell.exe", false),
        ] {
            assert_eq!(folder(id, name, target, args, WIN), Some(Folder::System), "{name}");
        }
    }
    #[test]
    fn what_belongs_to_the_hardware() {
        for (id, name, target) in [
            ("com.nvidia.nvapp", "NVIDIA App", r"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe"),
            ("AppUp.IntelGraphicsExperience_8j3eq9eme6ctt!App", "Intel® Graphics Command Center", ""),
            (r"{7C5A40EF}\Lenovo\Legion Arena\Legion Arena.exe", "Legion Arena", r"C:\Program Files (x86)\Lenovo\Legion Arena\Legion Arena.exe"),
            ("ElevocTechnologyCo.Ltd.SmartMicrophoneSettings_ttaqwwhyt5s6t!App", "Lenovo Smart Noise Cancellation", ""),
            (r"{7C5A40EF}\AULA\F75\OemDrv.exe", "AULA F75", r"C:\Program Files (x86)\AULA\F75\OemDrv.exe"),
            (r"{6D809377}\Tablet\Wacom\Professional_CPL.exe", "Wacom Tablet Properties", r"C:\Program Files\Tablet\Wacom\Professional_CPL.exe"),
        ] {
            assert_eq!(folder(id, name, target, false, WIN), Some(Folder::Drivers), "{name}");
        }
    }
    #[test]
    fn what_programs_are_written_with() {
        for (id, name, target, args) in [
            ("Microsoft.VisualStudioCode", "Visual Studio Code", r"C:\Users\a\AppData\Local\Programs\Microsoft VS Code\Code.exe", false),
            ("a", "Android Studio", r"C:\Users\a\AppData\Local\Programs\Android Studio\bin\studio64.exe", false),
            ("b", "IntelliJ IDEA", r"C:\Program Files\JetBrains\bin\idea64.exe", false),
            ("c", "Git Bash", r"C:\Program Files\Git\git-bash.exe", true),
            ("d", "IDLE (Python 3.9 64-bit)", r"C:\Users\a\AppData\Local\Programs\Python\Python39\pythonw.exe", true),
            ("com.unity3d.unityhub", "Unity Hub", r"C:\Program Files\Unity Hub\Unity Hub.exe", false),
            ("Microsoft.VisualStudio.Installer", "Visual Studio Installer", r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\setup.exe", false),
            ("e", "Node.js command prompt", r"C:\Windows\System32\cmd.exe", true),
            ("f", "x64 Native Tools Command Prompt for VS 2022", r"C:\WINDOWS\system32\cmd.exe", true),
            ("Microsoft.WSL", "WSL", r"C:\Program Files\WSL\wsl.exe", false),
            ("Microsoft.AutoGenerated.{82ED66FD}", "Ubuntu", r"C:\Program Files\WSL\wsl.exe", true),
            ("Microsoft.Windows.DevHome_8wekyb3d8bbwe!App", "Dev Home", "", false),
        ] {
            assert_eq!(folder(id, name, target, args, WIN), Some(Folder::Coding), "{name}");
        }
    }
    #[test]
    fn programs_stay_outside() {
        for (id, name, target, args) in [
            ("Microsoft.Office.WINWORD.EXE.15", "Word", r"C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE", false),
            ("Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App", "XBOX", "", false),
            ("Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft", "Minecraft Launcher", "", false),
            ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify", "", false),
            ("Microsoft.AutoGenerated.{0}", "Somebody's script", r"C:\Windows\System32\cmd.exe", true),
            // A user may be called like a maker, and a game too.
            ("a", "Editor", r"C:\Users\dell\AppData\Local\Programs\Editor\editor.exe", false),
            ("b", "Unity of Command", r"C:\Program Files\Unity of Command\game.exe", false),
            ("c", "Pythonic Snakes", r"D:\Games\Python\snakes.exe", false),
            ("d", "Obsidian", r"C:\Program Files\Obsidian\Obsidian.exe", false),
            ("steam://rungameid/1", "Razer Game", "", false),
        ] {
            assert_eq!(folder(id, name, target, args, WIN), None, "{name}");
        }
        assert_eq!(folder("a", "Tool", r"C:\WINDOWS\system32\tool.exe", false, ""), None);
    }
    #[test]
    fn only_for_other_computers() {
        assert!(unavailable("MicrosoftWindows.Client.CoreAI_cw5n1h2txyewy!ClickToDoApp"));
        assert!(!unavailable("MicrosoftWindows.Client.CBS_cw5n1h2txyewy!WindowsBackup"));
    }
}
