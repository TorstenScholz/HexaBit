//! Adds the app to the application menu of the operating system – and
//! removes it again.
//!
//! The app is meant to be tried out directly after downloading. If the user
//! wants to keep it, this module copies the executable to a fixed per-user
//! location (no administrator rights needed) and creates a menu entry for it:
//!
//! | OS      | Program                                   | Menu entry                                              |
//! |---------|-------------------------------------------|---------------------------------------------------------|
//! | Windows | `%LOCALAPPDATA%\Programs\HexaBit\hexabit.exe` | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\HexaBit.lnk` |
//! | Linux   | `~/.local/bin/hexabit`                    | `~/.local/share/applications/hexabit.desktop` (+ icon) |
//! | macOS   | `~/Applications/HexaBit.app/Contents/MacOS/hexabit` | the app bundle `~/Applications/HexaBit.app`     |

use std::io;
use std::path::{Path, PathBuf};

use crate::app::APP_NAME;

/// File name of the executable (without extension).
pub const BINARY_NAME: &str = "hexabit";

const ICON_256: &[u8] = include_bytes!("../assets/icon/hexabit-256.png");
const ICON_512: &[u8] = include_bytes!("../assets/icon/hexabit-512.png");
const DESCRIPTION: &str = "Converts between decimal, hexadecimal, binary and octal";
/// macOS bundle identifier – also used to recognise our own bundle.
pub const BUNDLE_ID: &str = "io.github.torstenscholz.hexabit";
/// Windows: file next to the program copy that marks the folder as ours.
const MARKER_FILE: &str = "hexabit.installed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
    MacOs,
}

impl Platform {
    /// Platform the app was built for, `None` if menu entries are not supported.
    pub fn current() -> Option<Self> {
        if cfg!(windows) {
            Some(Self::Windows)
        } else if cfg!(target_os = "macos") {
            Some(Self::MacOs)
        } else if cfg!(target_os = "linux") {
            Some(Self::Linux)
        } else {
            None
        }
    }
}

/// Where the program and its menu entry live.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub platform: Platform,
    /// Permanent copy of the executable.
    pub program: PathBuf,
    /// Start menu shortcut, `.desktop` file or app bundle directory.
    pub entry: PathBuf,
    /// Icon file (Linux: PNG, macOS: ICNS inside the bundle). Windows uses
    /// the icon embedded in the executable.
    pub icon: Option<PathBuf>,
}

/// What [`remove`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    /// Menu entry and program copy are gone.
    Done,
    /// The menu entry is gone; the program copy is in use (Windows) and is
    /// deleted as soon as the app is closed.
    ProgramDeletedOnExit,
    /// An entry exists, but it was not created by HexaBit – nothing was removed.
    NotOurs,
}

impl Layout {
    /// Paths for `platform`. `env` looks up environment variables (injected
    /// for tests); `home` is the user's home directory.
    pub fn for_platform(
        platform: Platform,
        home: &Path,
        env: impl Fn(&str) -> Option<PathBuf>,
    ) -> Option<Self> {
        let absolute = |name: &str| env(name).filter(|p| p.is_absolute());
        Some(match platform {
            Platform::Windows => {
                let local = absolute("LOCALAPPDATA")?;
                let roaming = absolute("APPDATA")?;
                Self {
                    platform,
                    program: local
                        .join("Programs")
                        .join(APP_NAME)
                        .join(format!("{BINARY_NAME}.exe")),
                    entry: roaming
                        .join(r"Microsoft\Windows\Start Menu\Programs")
                        .join(format!("{APP_NAME}.lnk")),
                    icon: None,
                }
            }
            Platform::Linux => {
                let data = absolute("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
                Self {
                    platform,
                    program: home.join(".local/bin").join(BINARY_NAME),
                    entry: data
                        .join("applications")
                        .join(format!("{BINARY_NAME}.desktop")),
                    icon: Some(
                        data.join("icons/hicolor/256x256/apps")
                            .join(format!("{BINARY_NAME}.png")),
                    ),
                }
            }
            Platform::MacOs => {
                let bundle = home.join("Applications").join(format!("{APP_NAME}.app"));
                Self {
                    platform,
                    program: bundle.join("Contents/MacOS").join(BINARY_NAME),
                    icon: Some(
                        bundle
                            .join("Contents/Resources")
                            .join(format!("{BINARY_NAME}.icns")),
                    ),
                    entry: bundle,
                }
            }
        })
    }

    /// Paths for the running system, `None` if unsupported.
    pub fn current() -> Option<Self> {
        let home = std::env::home_dir()?;
        Self::for_platform(Platform::current()?, &home, |name| {
            std::env::var_os(name).map(PathBuf::from)
        })
    }

    /// Whether the menu entry exists.
    pub fn is_installed(&self) -> bool {
        self.entry.exists()
    }

    /// Whether the existing installation was created by HexaBit, so that it
    /// may be overwritten or deleted. Protects a foreign program or bundle
    /// that happens to use the same name.
    pub fn is_ours(&self) -> bool {
        match self.platform {
            Platform::Windows => self.marker().is_some_and(|m| m.is_file()),
            Platform::Linux => std::fs::read_to_string(&self.entry).is_ok_and(|entry| {
                entry.contains(&format!("\nExec={}\n", exec_quote(&self.program)))
                    && entry.contains(&format!("\nStartupWMClass={BINARY_NAME}\n"))
            }),
            Platform::MacOs => std::fs::read_to_string(self.entry.join("Contents/Info.plist"))
                .is_ok_and(|plist| plist.contains(&format!("<string>{BUNDLE_ID}</string>"))),
        }
    }

    /// Windows marker file (see [`MARKER_FILE`]).
    fn marker(&self) -> Option<PathBuf> {
        (self.platform == Platform::Windows)
            .then(|| self.program.parent().map(|dir| dir.join(MARKER_FILE)))
            .flatten()
    }
}

/// Copies `source` (normally the running executable) to its permanent place
/// and creates the menu entry.
pub fn add(layout: &Layout, source: &Path) -> io::Result<()> {
    // Never overwrite a foreign program or bundle of the same name.
    let occupied = layout.program.exists() || layout.entry.exists();
    if occupied && !layout.is_ours() && !same_file(source, &layout.program) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "{} already exists and was not created by {APP_NAME}",
                if layout.entry.exists() {
                    &layout.entry
                } else {
                    &layout.program
                }
                .display()
            ),
        ));
    }
    if let Some(dir) = layout.program.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Started from the installed copy: copying onto itself would destroy it.
    if !same_file(source, &layout.program) {
        std::fs::copy(source, &layout.program)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&layout.program, std::fs::Permissions::from_mode(0o755))?;
    }

    match layout.platform {
        Platform::Windows => {
            if let Some(marker) = layout.marker() {
                write_file(&marker, format!("{APP_NAME}\n").as_bytes())?;
            }
            create_shortcut(layout)?;
        }
        Platform::Linux => {
            let icon = layout.icon.as_ref().expect("Linux layout has an icon");
            write_file(icon, ICON_256)?;
            write_file(
                &layout.entry,
                desktop_entry(&layout.program, icon).as_bytes(),
            )?;
        }
        Platform::MacOs => {
            let contents = layout.entry.join("Contents");
            write_file(&contents.join("Info.plist"), info_plist().as_bytes())?;
            let icon = layout.icon.as_ref().expect("macOS layout has an icon");
            write_file(icon, &icns(&[(*b"ic08", ICON_256), (*b"ic09", ICON_512)]))?;
        }
    }
    Ok(())
}

/// Removes the menu entry and the program copy. `running` is the executable
/// of the running app.
pub fn remove(layout: &Layout, running: &Path) -> io::Result<Removal> {
    if !layout.is_ours() {
        // Nothing of ours to remove – but never touch someone else's entry.
        return Ok(if layout.is_installed() {
            Removal::NotOurs
        } else {
            Removal::Done
        });
    }
    let running_copy = same_file(running, &layout.program);
    match layout.platform {
        Platform::MacOs => {
            // The bundle contains everything; deleting a running program is
            // fine on Unix.
            remove_if_exists(&layout.entry, |p| std::fs::remove_dir_all(p))?;
            Ok(Removal::Done)
        }
        Platform::Linux => {
            remove_if_exists(&layout.entry, |p| std::fs::remove_file(p))?;
            if let Some(icon) = &layout.icon {
                remove_if_exists(icon, |p| std::fs::remove_file(p))?;
            }
            remove_if_exists(&layout.program, |p| std::fs::remove_file(p))?;
            Ok(Removal::Done)
        }
        Platform::Windows => {
            remove_if_exists(&layout.entry, |p| std::fs::remove_file(p))?;
            let remove_marker = || match layout.marker() {
                Some(marker) => remove_if_exists(&marker, |p| std::fs::remove_file(p)),
                None => Ok(()),
            };
            match remove_if_exists(&layout.program, |p| std::fs::remove_file(p)) {
                Ok(()) => {
                    remove_marker()?;
                    remove_program_dir(layout);
                    Ok(Removal::Done)
                }
                // A running executable cannot be deleted on Windows.
                Err(_) if running_copy => {
                    remove_marker()?;
                    delete_after_exit(layout)?;
                    Ok(Removal::ProgramDeletedOnExit)
                }
                Err(e) => Err(e),
            }
        }
    }
}

fn remove_if_exists(path: &Path, remove: impl Fn(&Path) -> io::Result<()>) -> io::Result<()> {
    match remove(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Removes the (now empty) program folder; leaves it alone if anything else
/// is inside.
fn remove_program_dir(layout: &Layout) {
    if let Some(dir) = layout.program.parent() {
        let _ = std::fs::remove_dir(dir);
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn write_file(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, data)
}

#[cfg(windows)]
fn create_shortcut(layout: &Layout) -> io::Result<()> {
    let mut link = mslnk::ShellLink::new(&layout.program).map_err(io::Error::other)?;
    link.set_name(Some(DESCRIPTION.into()));
    link.set_working_dir(
        layout
            .program
            .parent()
            .map(|dir| dir.to_string_lossy().into_owned()),
    );
    if let Some(dir) = layout.entry.parent() {
        std::fs::create_dir_all(dir)?;
    }
    link.create_lnk(&layout.entry).map_err(io::Error::other)
}

#[cfg(not(windows))]
fn create_shortcut(_layout: &Layout) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Start menu shortcuts can only be created on Windows",
    ))
}

/// Deletes the program copy once this process has exited.
#[cfg(windows)]
fn delete_after_exit(layout: &Layout) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "''"));
    let dir = layout.program.parent().unwrap_or(&layout.program);
    let script = format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; \
         Remove-Item -LiteralPath {file} -Force; \
         Remove-Item -LiteralPath {dir} -ErrorAction SilentlyContinue",
        pid = std::process::id(),
        file = quote(&layout.program),
        dir = quote(dir),
    );
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        // Not inside the program folder, otherwise it cannot be deleted.
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
}

#[cfg(not(windows))]
fn delete_after_exit(_layout: &Layout) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

/// Freedesktop menu entry for Linux.
pub fn desktop_entry(program: &Path, icon: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={APP_NAME}\n\
         Comment={DESCRIPTION}\n\
         Exec={exec}\n\
         Icon={icon}\n\
         Terminal=false\n\
         Categories=Development;Utility;Calculator;\n\
         StartupWMClass={BINARY_NAME}\n",
        exec = exec_quote(program),
        icon = icon.display(),
    )
}

/// Quotes a path for the `Exec` key (Desktop Entry Specification).
fn exec_quote(path: &Path) -> String {
    let mut quoted = String::from('"');
    for c in path.to_string_lossy().chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted
}

/// `Info.plist` of the macOS app bundle.
pub fn info_plist() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>{APP_NAME}</string>
    <key>CFBundleDisplayName</key><string>{APP_NAME}</string>
    <key>CFBundleIdentifier</key><string>{BUNDLE_ID}</string>
    <key>CFBundleExecutable</key><string>{BINARY_NAME}</string>
    <key>CFBundleIconFile</key><string>{BINARY_NAME}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>{version}</string>
    <key>CFBundleVersion</key><string>{version}</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
"#,
        version = env!("CARGO_PKG_VERSION"),
    )
}

/// Builds an Apple icon file from PNG images (`ic08` = 256 px, `ic09` = 512 px).
pub fn icns(images: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let total = 8 + images.iter().map(|(_, png)| 8 + png.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&(total as u32).to_be_bytes());
    for (kind, png) in images {
        out.extend_from_slice(kind);
        out.extend_from_slice(&((8 + png.len()) as u32).to_be_bytes());
        out.extend_from_slice(png);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Empty scratch directory, removed again when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("hexabit-install-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fake_program(dir: &Path) -> PathBuf {
        let source = dir.join("download").join("hexabit-download");
        write_file(&source, b"program").unwrap();
        source
    }

    fn no_env(_: &str) -> Option<PathBuf> {
        None
    }

    #[test]
    fn windows_paths_need_both_app_data_folders() {
        // Absolute on the system running the test (the layout requires that).
        let home = if cfg!(windows) {
            PathBuf::from(r"C:\Users\alice")
        } else {
            PathBuf::from("/home/alice")
        };
        assert_eq!(Layout::for_platform(Platform::Windows, &home, no_env), None);
        let (local, roaming) = (home.join("AppData/Local"), home.join("AppData/Roaming"));
        let env = |name: &str| match name {
            "LOCALAPPDATA" => Some(local.clone()),
            "APPDATA" => Some(roaming.clone()),
            _ => None,
        };
        let layout = Layout::for_platform(Platform::Windows, &home, env).unwrap();
        assert_eq!(
            layout.program,
            local.join("Programs").join("HexaBit").join("hexabit.exe")
        );
        assert_eq!(
            layout.entry,
            roaming
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join("HexaBit.lnk")
        );
        assert_eq!(layout.icon, None);
    }

    #[test]
    fn linux_paths_follow_xdg_data_home() {
        let home = Path::new("/home/alice");
        let layout = Layout::for_platform(Platform::Linux, home, no_env).unwrap();
        assert_eq!(layout.program, home.join(".local/bin/hexabit"));
        assert_eq!(
            layout.entry,
            home.join(".local/share/applications/hexabit.desktop")
        );

        // an absolute path on every OS the tests run on
        let data = std::env::temp_dir().join("data");
        let xdg = |name: &str| (name == "XDG_DATA_HOME").then(|| data.clone());
        let layout = Layout::for_platform(Platform::Linux, home, xdg).unwrap();
        assert_eq!(layout.entry, data.join("applications/hexabit.desktop"));
        // relative XDG paths are invalid and ignored
        let relative = |name: &str| (name == "XDG_DATA_HOME").then(|| PathBuf::from("data"));
        let layout = Layout::for_platform(Platform::Linux, home, relative).unwrap();
        assert!(layout.entry.starts_with(home));
    }

    #[test]
    fn macos_program_lives_inside_the_bundle() {
        let home = Path::new("/Users/alice");
        let layout = Layout::for_platform(Platform::MacOs, home, no_env).unwrap();
        assert_eq!(layout.entry, home.join("Applications/HexaBit.app"));
        assert!(layout.program.starts_with(&layout.entry));
        assert!(layout.icon.as_ref().unwrap().starts_with(&layout.entry));
    }

    #[test]
    fn desktop_entry_quotes_the_program_path() {
        let entry = desktop_entry(
            Path::new("/home/a b/$x/hexabit"),
            Path::new("/icons/hexabit.png"),
        );
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("Exec=\"/home/a b/\\$x/hexabit\"\n"));
        assert!(entry.contains("Icon=/icons/hexabit.png\n"));
        assert!(entry.contains("Name=HexaBit\n"));
    }

    #[test]
    fn info_plist_names_the_executable_and_version() {
        let plist = info_plist();
        assert!(plist.contains("<key>CFBundleExecutable</key><string>hexabit</string>"));
        assert!(plist.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn icns_has_correct_lengths() {
        let data = icns(&[(*b"ic08", b"abc"), (*b"ic09", b"de")]);
        assert_eq!(&data[0..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize,
            data.len()
        );
        assert_eq!(&data[8..12], b"ic08");
        assert_eq!(u32::from_be_bytes(data[12..16].try_into().unwrap()), 11);
        assert_eq!(&data[16..19], b"abc");
        assert_eq!(&data[19..23], b"ic09");
    }

    #[test]
    fn linux_add_and_remove() {
        let scratch = Scratch::new("linux");
        let source = fake_program(&scratch.0);
        let layout = Layout::for_platform(Platform::Linux, &scratch.0, no_env).unwrap();
        assert!(!layout.is_installed());

        add(&layout, &source).unwrap();
        assert!(layout.is_installed());
        assert_eq!(std::fs::read(&layout.program).unwrap(), b"program");
        assert_eq!(
            std::fs::read(layout.icon.as_ref().unwrap()).unwrap(),
            ICON_256
        );
        let entry = std::fs::read_to_string(&layout.entry).unwrap();
        assert!(entry.contains(&format!("Exec={}\n", exec_quote(&layout.program))));

        assert_eq!(remove(&layout, &source).unwrap(), Removal::Done);
        assert!(!layout.is_installed());
        assert!(!layout.program.exists());
        assert!(!layout.icon.as_ref().unwrap().exists());
        // the downloaded file is left alone
        assert!(source.exists());
    }

    #[test]
    fn macos_add_and_remove() {
        let scratch = Scratch::new("macos");
        let source = fake_program(&scratch.0);
        let layout = Layout::for_platform(Platform::MacOs, &scratch.0, no_env).unwrap();

        add(&layout, &source).unwrap();
        assert!(layout.is_installed());
        assert_eq!(std::fs::read(&layout.program).unwrap(), b"program");
        assert!(layout.entry.join("Contents/Info.plist").exists());
        let icon = std::fs::read(layout.icon.as_ref().unwrap()).unwrap();
        assert_eq!(&icon[0..4], b"icns");

        assert_eq!(remove(&layout, &source).unwrap(), Removal::Done);
        assert!(!layout.entry.exists());
        assert!(source.exists());
    }

    #[test]
    fn adding_from_the_installed_copy_keeps_it() {
        let scratch = Scratch::new("self");
        let source = fake_program(&scratch.0);
        let layout = Layout::for_platform(Platform::Linux, &scratch.0, no_env).unwrap();
        add(&layout, &source).unwrap();
        // started from the installed copy and added again
        add(&layout, &layout.program).unwrap();
        assert_eq!(std::fs::read(&layout.program).unwrap(), b"program");
    }

    #[test]
    fn removing_twice_is_harmless() {
        let scratch = Scratch::new("twice");
        let layout = Layout::for_platform(Platform::Linux, &scratch.0, no_env).unwrap();
        assert_eq!(remove(&layout, Path::new("x")).unwrap(), Removal::Done);
    }

    #[test]
    fn foreign_entries_are_neither_removed_nor_overwritten() {
        let scratch = Scratch::new("foreign");
        let source = fake_program(&scratch.0);
        let root = scratch.0.clone();
        let env = move |name: &str| match name {
            "LOCALAPPDATA" => Some(root.join("Local")),
            "APPDATA" => Some(root.join("Roaming")),
            _ => None,
        };
        for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
            let layout = Layout::for_platform(platform, &scratch.0, &env).unwrap();
            // Another program of the same name, installed by someone else.
            write_file(&layout.program, b"foreign program").unwrap();
            if platform == Platform::MacOs {
                write_file(
                    &layout.entry.join("Contents/Info.plist"),
                    b"<string>com.example.other</string>",
                )
                .unwrap();
            } else {
                write_file(&layout.entry, b"foreign entry").unwrap();
            }
            assert!(layout.is_installed(), "{platform:?}");
            assert!(!layout.is_ours(), "{platform:?}");

            assert_eq!(remove(&layout, &source).unwrap(), Removal::NotOurs);
            assert!(layout.entry.exists(), "{platform:?}");
            let err = add(&layout, &source).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::AlreadyExists, "{platform:?}");
            assert_eq!(
                std::fs::read(&layout.program).unwrap(),
                b"foreign program",
                "{platform:?}"
            );
        }
    }

    #[test]
    fn own_installations_are_recognised() {
        let scratch = Scratch::new("ours");
        let source = fake_program(&scratch.0);
        for platform in [Platform::Linux, Platform::MacOs] {
            let layout = Layout::for_platform(platform, &scratch.0, no_env).unwrap();
            assert!(!layout.is_ours());
            add(&layout, &source).unwrap();
            assert!(layout.is_ours(), "{platform:?}");
            assert!(info_plist().contains(BUNDLE_ID));
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_add_and_remove() {
        let scratch = Scratch::new("windows");
        let source = fake_program(&scratch.0);
        let root = scratch.0.clone();
        let env = move |name: &str| match name {
            "LOCALAPPDATA" => Some(root.join("Local")),
            "APPDATA" => Some(root.join("Roaming")),
            _ => None,
        };
        let layout = Layout::for_platform(Platform::Windows, &scratch.0, env).unwrap();

        add(&layout, &source).unwrap();
        assert!(layout.is_installed());
        assert!(layout.is_ours());
        assert_eq!(std::fs::read(&layout.program).unwrap(), b"program");
        // a shell link starts with its header size (0x4C)
        assert_eq!(
            &std::fs::read(&layout.entry).unwrap()[0..4],
            &[0x4C, 0, 0, 0]
        );

        assert_eq!(remove(&layout, &source).unwrap(), Removal::Done);
        assert!(!layout.is_installed());
        assert!(!layout.program.parent().unwrap().exists());
        assert!(source.exists());
    }
}
