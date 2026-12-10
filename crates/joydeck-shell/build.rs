use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }

    for variable in ["WINDIR", "WindowsSdkDir", "ProgramFiles(x86)"] {
        println!("cargo:rerun-if-env-changed={variable}");
    }

    let windows = env::var_os("WINDIR")
        .ok_or("Building the Windows JoyDeck adapters requires the .NET Framework C# compiler")?;
    let framework = PathBuf::from(windows).join("Microsoft.NET/Framework64/v4.0.30319");
    let compiler = framework.join("csc.exe");
    let metadata = windows_metadata()?;
    let output = PathBuf::from(env::var_os("OUT_DIR").ok_or("Cargo did not supply OUT_DIR")?);
    println!("cargo:rerun-if-changed={}", compiler.display());
    println!("cargo:rerun-if-changed={}", metadata.display());

    for (name, references) in [
        (
            "media",
            &["WPF/WindowsBase.dll", "WPF/PresentationCore.dll"][..],
        ),
        (
            "print",
            &["System.Drawing.dll", "System.Windows.Forms.dll"][..],
        ),
        (
            "video",
            &[
                "System.Runtime.WindowsRuntime.dll",
                "System.Runtime.dll",
                "System.Threading.Tasks.dll",
            ][..],
        ),
    ] {
        let mut references = references
            .iter()
            .map(|path| framework.join(path))
            .collect::<Vec<_>>();
        if name == "video" {
            references.push(metadata.clone());
        }
        compile_adapter(&compiler, &output, name, &references)?;
    }
    println!("cargo:rustc-env=JOYDECK_WINDOWS_CSC={}", compiler.display());
    println!(
        "cargo:rustc-env=JOYDECK_WINDOWS_WINMD={}",
        metadata.display()
    );
    Ok(())
}

fn windows_metadata() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let program_files =
        env::var_os("ProgramFiles(x86)").unwrap_or_else(|| "C:/Program Files (x86)".into());
    let default_sdk = PathBuf::from(program_files).join("Windows Kits/10");
    env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .into_iter()
        .chain([default_sdk])
        .filter_map(|root| fs::read_dir(root.join("UnionMetadata")).ok())
        .find_map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let version = entry
                        .file_name()
                        .to_str()?
                        .split('.')
                        .map(str::parse::<u32>)
                        .collect::<Result<Vec<_>, _>>()
                        .ok()?;
                    let winmd = entry.path().join("Windows.winmd");
                    (version.len() == 4 && winmd.is_file()).then_some((version, winmd))
                })
                .max_by(|a, b| a.0.cmp(&b.0))
                .map(|(_, winmd)| winmd)
        })
        .ok_or_else(|| {
            "Windows SDK UnionMetadata/Windows.winmd is required to build the JoyDeck MP4 adapter"
                .into()
        })
}

fn compile_adapter(
    compiler: &Path,
    output: &Path,
    name: &str,
    references: &[PathBuf],
) -> Result<(), Box<dyn std::error::Error>> {
    let source = Path::new("native").join(format!("{name}-windows.cs"));
    println!("cargo:rerun-if-changed={}", source.display());
    let target = output.join(format!("joydeck-{name}-windows.exe"));
    let framework = compiler
        .parent()
        .ok_or("Windows .NET Framework directory is missing")?;
    let mut command = Command::new(compiler);
    // These managed adapters use the installed CLR on both x64 and ARM64.
    command.args([
        "/nologo",
        "/noconfig",
        "/target:exe",
        "/optimize+",
        "/platform:anycpu",
        "/utf8output",
    ]);
    command.arg(prefixed_path("/out:", &target));
    command.arg(prefixed_path("/reference:", &framework.join("System.dll")));
    command.arg(prefixed_path(
        "/reference:",
        &framework.join("System.Web.Extensions.dll"),
    ));
    command.args(
        references
            .iter()
            .map(|reference| prefixed_path("/reference:", reference)),
    );
    let result = command.arg(source).output().map_err(|error| {
        format!(
            "Cannot run the .NET Framework C# compiler at {}: {error}",
            compiler.display()
        )
    })?;
    if !result.status.success() {
        return Err(format!(
            "Windows {name} adapter compilation failed ({}):\n{}{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(())
}

fn prefixed_path(prefix: &str, path: &Path) -> std::ffi::OsString {
    let mut arg = std::ffi::OsString::from(prefix);
    arg.push(path);
    arg
}
