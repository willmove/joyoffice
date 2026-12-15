use std::ffi::OsStr;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;

const BOOTSTRAPPED: &str = "JOYOFFICE_GRAPHICS_BOOTSTRAPPED";
const FORCE: &str = "JOYOFFICE_SOFTWARE_GPU";
const DISABLE: &str = "JOYOFFICE_DISABLE_SOFTWARE_GPU";

/// Add the user-installed Vulkan software runtime on hosts without a render node.
/// Hardware drivers stay ahead of lavapipe, and an explicit driver selection is preserved.
pub fn prepare_desktop_graphics() -> Result<(), String> {
    check_display(
        std::env::var_os("DISPLAY").as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").as_deref(),
        |address| UnixStream::connect_addr(address).map(drop),
    )?;
    if env_flag(BOOTSTRAPPED)
        || env_flag(DISABLE)
        || std::env::var_os(FORCE).is_some_and(|value| value == "0")
    {
        return Ok(());
    }
    if !env_flag(FORCE)
        && (std::env::var_os("VK_ICD_FILENAMES").is_some()
            || std::env::var_os("VK_DRIVER_FILES").is_some()
            || has_render_node())
    {
        return Ok(());
    }
    let Some(runtime) = Runtime::discover() else {
        if env_flag(FORCE) {
            return Err(
                "JOYOFFICE_SOFTWARE_GPU=1 requires a complete JoyOffice graphics runtime".into(),
            );
        }
        return Ok(());
    };
    eprintln!("JoyOffice: no render node found; enabling the Vulkan software fallback");
    runtime.exec()
}

// GPUI panics if its initial X11 connection fails. Check only the standard
// local transport here. X authentication, forwarded displays and Wayland
// (which GPUI prefers over X11) stay with the platform backend.
fn check_display(
    display: Option<&OsStr>,
    wayland: Option<&OsStr>,
    mut connect: impl FnMut(&SocketAddr) -> std::io::Result<()>,
) -> Result<(), String> {
    if wayland.is_some_and(|name| !name.is_empty()) {
        return Ok(());
    }
    let Some(display) = display.filter(|name| !name.is_empty()) else {
        return Err("No graphical session. Start from a desktop with DISPLAY or WAYLAND_DISPLAY, or use the CLI.".into());
    };
    let display = display.to_str().ok_or("DISPLAY is not valid UTF-8")?;
    let Some(local) = display.strip_prefix(':') else {
        return Ok(());
    };
    let (number, screen) = local.split_once('.').unwrap_or((local, "0"));
    let parse = |part: &str| {
        part.parse::<u32>()
            .ok()
            .filter(|_| part.bytes().all(|b| b.is_ascii_digit()))
            .ok_or_else(|| format!("Invalid local X11 DISPLAY {display:?}"))
    };
    let number = parse(number)?;
    parse(screen)?;
    // Both Linux abstract and filesystem sockets are valid. Do not assume
    // that a visible socket file means this process can connect to it.
    let path = format!("/tmp/.X11-unix/X{number}");
    SocketAddr::from_abstract_name(&path)
        .and_then(|address| connect(&address))
        .or_else(|_| SocketAddr::from_pathname(&path).and_then(|address| connect(&address)))
        .map_err(|error| {
            format!("Cannot connect to local X11 display {display:?}: {error}. Check desktop session access or use the CLI.")
        })
}

fn env_flag(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|value| value == "1")
}

fn has_render_node() -> bool {
    std::fs::read_dir("/dev/dri")
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .any(|entry| is_render_node(&entry.file_name().to_string_lossy()))
}

fn is_render_node(name: &str) -> bool {
    name.strip_prefix("renderD").is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    })
}

struct Runtime {
    loader: PathBuf,
    glibc: PathBuf,
    graphics: PathBuf,
    mesa: PathBuf,
    icd: PathBuf,
}

impl Runtime {
    fn discover() -> Option<Self> {
        let root = std::env::var_os("JOYOFFICE_RUNTIME_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".local/share/joyoffice/runtime"))
            })?;
        Self::at(root)
    }

    fn at(root: PathBuf) -> Option<Self> {
        let lib = root.join("glibc2.39/usr/lib/x86_64-linux-gnu");
        let runtime = Runtime {
            loader: lib.join("ld-linux-x86-64.so.2"),
            glibc: lib,
            graphics: root.join("graphics/usr/lib/x86_64-linux-gnu"),
            mesa: root.join("mesa-vulkan/usr/lib/x86_64-linux-gnu"),
            icd: root.join("lvp_icd.json"),
        };
        let complete = [
            &runtime.loader,
            &runtime.glibc.join("libc.so.6"),
            &runtime.graphics.join("libvulkan.so.1"),
            &runtime.mesa.join("libvulkan_lvp.so"),
            &runtime.icd,
        ]
        .into_iter()
        .all(|path| path.is_file());
        complete.then_some(runtime)
    }

    fn exec(self) -> Result<(), String> {
        use std::os::unix::process::CommandExt;

        let library_path = std::env::join_paths(self.library_paths())
            .map_err(|error| format!("invalid software graphics library path: {error}"))?;
        let drivers = std::env::join_paths(icd_files(&self.icd))
            .map_err(|error| format!("invalid Vulkan driver path: {error}"))?;
        let executable = std::env::current_exe()
            .map_err(|error| format!("cannot locate the application executable: {error}"))?;
        let mut command = Command::new(&self.loader);
        command
            .arg("--library-path")
            .arg(&library_path)
            .arg(executable)
            .args(std::env::args_os().skip(1))
            .env(BOOTSTRAPPED, "1")
            .env("GCONV_PATH", self.glibc.join("gconv"))
            .env("LD_LIBRARY_PATH", &library_path)
            .env("VK_ICD_FILENAMES", drivers)
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            .env("GALLIUM_DRIVER", "llvmpipe")
            .env("RAYON_NUM_THREADS", "1");
        let mesa_egl = Path::new("/usr/share/glvnd/egl_vendor.d/50_mesa.json");
        if mesa_egl.is_file() {
            command
                .env("__EGL_VENDOR_LIBRARY_FILENAMES", mesa_egl)
                .env("__GLX_VENDOR_LIBRARY_NAME", "mesa");
        }
        let error = command.exec();
        Err(format!(
            "cannot start the software graphics runtime: {error}"
        ))
    }

    fn library_paths(&self) -> Vec<PathBuf> {
        let mut paths = vec![
            self.glibc.clone(),
            self.graphics.clone(),
            self.mesa.clone(),
            PathBuf::from("/lib/x86_64-linux-gnu"),
            PathBuf::from("/usr/lib/x86_64-linux-gnu"),
        ];
        if let Some(existing) = std::env::var_os("LD_LIBRARY_PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        paths
    }
}

fn icd_files(software: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for directory in [
        PathBuf::from("/usr/local/share/vulkan/icd.d"),
        PathBuf::from("/usr/share/vulkan/icd.d"),
    ] {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .collect();
        entries.sort();
        paths.extend(entries);
    }
    paths.push(software.to_path_buf());
    paths
}

#[cfg(test)]
mod tests {
    use super::{SocketAddrExt, check_display};
    use std::ffi::OsStr;
    use std::io::ErrorKind;

    #[test]
    fn missing_or_empty_display_is_an_error() {
        for display in [None, Some(OsStr::new(""))] {
            let result = check_display(display, Some(OsStr::new("")), |_| Ok(()));
            assert!(result.is_err_and(|error| error.contains("WAYLAND_DISPLAY")));
        }
    }

    #[test]
    fn invalid_display_names_are_rejected_before_connecting() {
        use std::os::unix::ffi::OsStrExt;
        for display in [":", ":+1", ":1.", ":1.bad", ":1.2.3", ":1/other"] {
            assert!(check_display(Some(OsStr::new(display)), None, |_| Ok(())).is_err());
        }
        assert!(check_display(Some(OsStr::from_bytes(b":\xff")), None, |_| Ok(())).is_err());
    }

    #[test]
    fn wayland_and_forwarded_displays_do_not_probe_local_x11() {
        for (display, wayland) in [
            (Some(":1"), Some("wayland-0")),
            (None, Some("wayland-0")),
            (Some("localhost:10.0"), None),
        ] {
            let mut probed = false;
            let result = check_display(display.map(OsStr::new), wayland.map(OsStr::new), |_| {
                probed = true;
                Err(ErrorKind::PermissionDenied.into())
            });
            assert!(result.is_ok() && !probed);
        }
    }

    #[test]
    fn local_x11_accepts_either_socket_and_ignores_screen_number() {
        for abstract_available in [true, false] {
            let mut attempts = 0;
            let result = check_display(Some(OsStr::new(":12.1")), None, |address| {
                attempts += 1;
                if let Some(name) = address.as_abstract_name() {
                    assert_eq!(name, b"/tmp/.X11-unix/X12");
                    if !abstract_available {
                        return Err(ErrorKind::ConnectionRefused.into());
                    }
                } else {
                    assert_eq!(
                        address.as_pathname(),
                        Some(std::path::Path::new("/tmp/.X11-unix/X12"))
                    );
                }
                Ok(())
            });
            assert!(result.is_ok());
            assert_eq!(attempts, if abstract_available { 1 } else { 2 });
        }
    }

    #[test]
    fn denied_local_x11_reports_display_and_os_error() {
        let result = check_display(Some(OsStr::new(":1")), None, |_| {
            Err(ErrorKind::PermissionDenied.into())
        });
        assert!(result.is_err_and(|message| message.contains(":1")
            && message.contains(&ErrorKind::PermissionDenied.to_string())));
    }

    #[test]
    fn render_nodes_are_distinct_from_card_devices() {
        assert!(super::is_render_node("renderD128"));
        assert!(!super::is_render_node("card0"));
        assert!(!super::is_render_node("renderD"));
        assert!(!super::is_render_node("renderDvirtual"));
    }

    #[test]
    fn software_driver_is_the_last_candidate() {
        let software = std::path::Path::new("/tmp/joyoffice-lvp.json");
        assert_eq!(
            super::icd_files(software).last(),
            Some(&software.to_path_buf())
        );
    }

    #[test]
    fn runtime_rejects_an_incomplete_tree() {
        assert!(super::Runtime::at(std::path::PathBuf::from("/definitely/missing")).is_none());
    }
}
