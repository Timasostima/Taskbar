//! The folders in the list of all apps: what comes with Windows, what belongs to the hardware, and what programs are written with.
//! And those the user makes.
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
    fn key(self) -> &'static str {
        match self {
            Folder::System => "#system",
            Folder::Drivers => "#drivers",
            Folder::Coding => "#coding",
        }
    }
}

/// Where an app can be in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Built(Folder),
    /// One the user made, by its name.
    Own(String),
}

/// In no folder, although there is one it would belong in.
const NOWHERE: &str = "#none";
/// How long the name of a folder can be.
const LONGEST: usize = 40;

/// What the user changed about the folders.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folders {
    /// The folders the user made. No name begins with `#`.
    pub own: Vec<String>,
    /// The apps that were moved: the name of a folder, or `#system`, `#drivers`, `#coding`, `#none`.
    pub apps: BTreeMap<String, String>,
}
fn clean(name: &str) -> String {
    name.trim().trim_start_matches('#').trim_start().chars().take(LONGEST).collect::<String>().trim_end().to_string()
}
impl Folders {
    /// Where an app is. `usual` is where it belongs as long as nobody has moved it.
    pub fn of(&self, id: &str, usual: Option<Folder>) -> Option<Place> {
        let usual = usual.map(Place::Built);
        match self.apps.get(id).map(String::as_str) {
            None => usual,
            Some(NOWHERE) => None,
            Some(k) => Folder::ALL.into_iter().find(|f| f.key() == k).map(Place::Built).or_else(|| self.own.iter().find(|o| *o == k).cloned().map(Place::Own)).or(usual),
        }
    }
    pub fn put(&mut self, id: &str, usual: Option<Folder>, to: Option<&Place>) {
        self.apps.remove(id);
        if to != usual.map(Place::Built).as_ref() {
            let key = match to {
                None => NOWHERE,
                Some(Place::Built(f)) => f.key(),
                Some(Place::Own(name)) => name,
            };
            self.apps.insert(id.into(), key.into());
        }
    }
    /// Make a folder. Returns its name, which has a number when there already is one like it.
    pub fn add(&mut self, name: &str) -> String {
        let name = clean(name);
        let mut free = name.clone();
        for n in 2.. {
            if !free.is_empty() && !self.own.contains(&free) {
                break;
            }
            free = format!("{name} {n}").trim_start().to_string();
        }
        self.own.push(free.clone());
        free
    }
    /// Returns the name it has now, or nothing if it keeps the old one.
    pub fn rename(&mut self, old: &str, new: &str) -> Option<String> {
        let new = clean(new);
        if new.is_empty() || self.own.contains(&new) {
            return None;
        }
        *self.own.iter_mut().find(|o| *o == old)? = new.clone();
        for v in self.apps.values_mut().filter(|v| *v == old) {
            v.clone_from(&new);
        }
        Some(new)
    }
    /// The apps in it go back to where they belong.
    pub fn remove(&mut self, name: &str) {
        self.own.retain(|o| o != name);
        self.apps.retain(|_, v| v != name);
    }
    /// Whatever was written into the file by hand.
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.own.retain(|o| clean(o) == *o && !o.is_empty() && seen.insert(o.clone()));
    }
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
        let (sys, own) = (Some(Folder::System), |n: &str| Some(Place::Own(n.into())));
        assert_eq!(f.of("a", sys), Some(Place::Built(Folder::System)));
        assert_eq!((f.add("Games"), f.add(" Games "), f.add("#")), ("Games".into(), "Games 2".into(), "2".into()));
        f.put("a", sys, own("Games").as_ref());
        f.put("b", None, Some(&Place::Built(Folder::Coding)));
        f.put("c", sys, None);
        assert_eq!((f.of("a", sys), f.of("b", None), f.of("c", sys)), (own("Games"), Some(Place::Built(Folder::Coding)), None));
        // Back where it belongs there is nothing to remember.
        f.put("c", sys, Some(&Place::Built(Folder::System)));
        assert!(!f.apps.contains_key("c"));
        assert_eq!(f.rename("Games", "Games 2"), None);
        assert_eq!(f.rename("Games", "  "), None);
        assert_eq!(f.rename("Games", "Play").as_deref(), Some("Play"));
        assert_eq!(f.of("a", sys), own("Play"));
        f.remove("Play");
        assert_eq!(f.of("a", sys), Some(Place::Built(Folder::System)));
    }
    #[test]
    fn folders_written_by_hand() {
        let mut f = Folders { own: ["A", "A", "", "#none", " B"].map(String::from).to_vec(), apps: [("x".to_string(), "Gone".to_string())].into() };
        f.repair();
        assert_eq!(f.own, ["A"]);
        assert_eq!(f.of("x", None), None);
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
