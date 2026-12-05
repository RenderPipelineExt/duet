use std::{fs, io, path::PathBuf};

const ENTRY_NAME: &str = "duet-tray.desktop";

pub fn is_enabled() -> bool {
    match user_entry().and_then(|path| fs::read_to_string(path).ok()) {
        Some(entry) => !entry.lines().any(|line| line.trim() == "Hidden=true"),
        None => PathBuf::from("/etc/xdg/autostart")
            .join(ENTRY_NAME)
            .exists(),
    }
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let path = user_entry()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no config directory"))?;
    let exec = std::env::current_exe()
        .ok()
        .filter(|exe| !exe.starts_with("/usr"))
        .map_or_else(|| "duet-gui".to_owned(), |exe| exe.display().to_string());

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        path,
        format!(
            "[Desktop Entry]\nType=Application\nName=duet tray\nComment=Controller battery and settings in the system tray\nExec={exec} --tray\nIcon=duet\nTerminal=false\nX-GNOME-Autostart-enabled={enabled}\nHidden={}\n",
            !enabled
        ),
    )
}

fn user_entry() -> Option<PathBuf> {
    Some(dirs_config()?.join("autostart").join(ENTRY_NAME))
}

fn dirs_config() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}
