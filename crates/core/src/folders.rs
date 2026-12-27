//! The folders in the list of all apps: what comes with Windows, what belongs to the hardware, and what programs are written with.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    System,
    Drivers,
    Coding,
}
impl Folder {
    pub const ALL: [Folder; 3] = [Folder::System, Folder::Drivers, Folder::Coding];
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
