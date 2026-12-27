//! What does not belong in the list of all apps: installers, uninstallers, manuals, the tools of developers and the
//! management consoles of Windows. Search still finds all of them; only the list leaves them out.

/// Words that mark a shortcut as something next to a program rather than the program itself.
const WORDS: &[&str] = &[
    "uninstall",
    "installer",
    "install additional",
    "setup",
    "check for updates",
    "update utility",
    "updater",
    "documentation",
    " docs",
    "manual",
    "release notes",
    "readme",
    "faq",
    "website",
    "support center",
    "report a problem",
    "reset preferences",
    "sample ",
    "telemetry",
    "language preferences",
    "command prompt for vs",
    "powershell for vs",
    "tools command prompt",
    "app cert kit",
    "software development kit",
    "application verifier",
    "debuggable package manager",
    "database compare",
    "spreadsheet compare",
    // Consoles of Windows that start with arguments, which makes the app list forget their program.
    "resource monitor",
    "performance monitor",
    "computer management",
    "event viewer",
    "task scheduler",
];
/// Starts of names that are settings or information about a program.
const STARTS: &[&str] = &["about ", "configure "];
/// Programs of Windows that are management tools; all of them are also in Windows Tools.
const TOOLS: &[&str] = &[
    "regedit.exe",
    "msconfig.exe",
    "msinfo32.exe",
    "perfmon.exe",
    "dfrgui.exe",
    "cleanmgr.exe",
    "recoverydrive.exe",
    "mdsched.exe",
    "psr.exe",
    "charmap.exe",
    "iscsicpl.exe",
    "odbcad32.exe",
    "powershell_ise.exe",
    "appverif.exe",
    "hh.exe",
];

/// Whether an app with this name, whose shortcut points at `target` (empty if none or unknown), is left out of the list.
/// `windows` is the folder of Windows, such as `C:\Windows`.
pub fn clutter(name: &str, target: &str, windows: &str) -> bool {
    let name = name.to_lowercase();
    if WORDS.iter().any(|w| name.contains(w)) || STARTS.iter().any(|s| name.starts_with(s)) {
        return true;
    }
    // A prepared command prompt of some program, but not the Command Prompt itself.
    if name.contains("command prompt") && name != "command prompt" {
        return true;
    }
    let target = target.to_lowercase();
    let windows = windows.trim_end_matches('\\').to_lowercase();
    if windows.is_empty() || !target.starts_with(&format!("{windows}\\")) {
        return false;
    }
    let file = target.rsplit('\\').next().unwrap_or_default();
    file.ends_with(".msc") || TOOLS.contains(&file) || target.contains("\\syswow64\\")
}

#[cfg(test)]
mod tests {
    use super::clutter;
    const WIN: &str = r"C:\WINDOWS";

    #[test]
    fn programs_stay() {
        for (name, target) in [
            ("Command Prompt", r"C:\WINDOWS\system32\cmd.exe"),
            ("Windows PowerShell", r"C:\WINDOWS\system32\WindowsPowerShell\v1.0\powershell.exe"),
            ("Task Manager", r"C:\WINDOWS\system32\taskmgr.exe"),
            ("Magnifier", r"C:\WINDOWS\system32\magnify.exe"),
            ("Windows Tools", r"C:\WINDOWS\system32\control.exe"),
            ("Visual Studio Code", r"C:\Users\a\AppData\Local\Programs\Microsoft VS Code\Code.exe"),
            ("Steam", r"C:\Program Files (x86)\Steam\steam.exe"),
            ("Windows Media Player Legacy", r"C:\Program Files (x86)\Windows Media Player\wmplayer.exe"),
            ("Git Bash", r"C:\Program Files\Git\git-bash.exe"),
            ("Python 3.9 (64-bit)", r"C:\Users\a\AppData\Local\Programs\Python\Python39\python.exe"),
            ("Calculator", ""),
            ("Settings", ""),
            ("Get Started", ""),
            ("Audacity (32-bit)", r"C:\Program Files (x86)\Audacity\audacity.exe"),
            ("Sampler", r"C:\Program Files\Sampler\sampler.exe"),
        ] {
            assert!(!clutter(name, target, WIN), "{name}");
        }
    }
    #[test]
    fn helpers_go() {
        for (name, target) in [
            ("Uninstall Node.js", r"C:\Windows\SysWOW64\msiexec.exe"),
            ("Visual Studio Installer", r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\setup.exe"),
            ("Install Additional Tools for Node.js", ""),
            ("Check For Updates", r"C:\Program Files\Java\jre-1.8\bin\javacpl.exe"),
            ("Wacom Update Utility", r"C:\Program Files\Tablet\Wacom\Wacom_UpdateUtil.exe"),
            ("About Java", r"C:\Program Files\Java\jre-1.8\bin\javacpl.exe"),
            ("Configure Java", r"C:\Program Files\Java\jre-1.8\bin\javacpl.exe"),
            ("Python 3.9 Manuals (64-bit)", r"C:\WINDOWS\hh.exe"),
            ("Python 3.9 Module Docs (64-bit)", r"C:\Users\a\AppData\Local\Programs\Python\Python39\python.exe"),
            ("Report a Problem with Unity", r"C:\Program Files\Unity\BugReporter\UnityBugReporter.exe"),
            ("VLC media player - reset preferences and cache files", r"C:\Program Files\VideoLAN\VLC\vlc.exe"),
            ("Telemetry Log for Office", r"C:\Program Files\Microsoft Office\root\Office16\msoev.exe"),
            ("Office Language Preferences", r"C:\Program Files\Microsoft Office\root\Office16\SETLANG.EXE"),
            ("Developer Command Prompt for VS 2022", ""),
            ("x64 Native Tools Command Prompt for VS 2022", ""),
            ("Developer PowerShell for VS 2022", ""),
            ("Node.js command prompt", ""),
            ("Windows Software Development Kit", r"C:\WINDOWS\explorer.exe"),
            ("Windows PowerShell (x86)", r"C:\WINDOWS\syswow64\WindowsPowerShell\v1.0\powershell.exe"),
            ("ODBC Data Sources (32-bit)", r"C:\WINDOWS\syswow64\odbcad32.exe"),
            ("Resource Monitor", ""),
            ("Event Viewer", ""),
            ("Computer Management", ""),
            ("Task Scheduler", ""),
            ("Performance Monitor", ""),
        ] {
            assert!(clutter(name, target, WIN), "{name}");
        }
    }
    #[test]
    fn consoles_of_windows_go() {
        for target in [r"C:\WINDOWS\system32\services.msc", r"C:\WINDOWS\regedit.exe", r"C:\WINDOWS\system32\WindowsPowerShell\v1.0\PowerShell_ISE.exe"] {
            assert!(clutter("Anything", target, WIN), "{target}");
            assert!(clutter("Anything", target, r"c:\windows\"), "{target}");
        }
        // The same names outside the folder of Windows are somebody's own programs.
        assert!(!clutter("Tool", r"D:\Apps\regedit.exe", WIN));
        assert!(!clutter("Tool", r"C:\WINDOWS\system32\services.msc", ""));
    }
}
