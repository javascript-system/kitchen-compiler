use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Gnu,
    Clang,
    Msvc,
}

#[derive(Clone, Debug)]
pub struct Toolchain {
    pub family: Family,
    pub program: String,
}

pub struct BuildRequest<'a> {
    pub source: &'a Path,
    pub output: &'a Path,
    pub optimization: &'a str,
    pub assembly: Option<PathBuf>,
    /// `-ib`: produce only the assembly, never the executable.
    pub skip_binary: bool,
    pub verbose: bool,
}

fn available(program: &str, probe: &str) -> bool {
    Command::new(program)
        .arg(probe)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_or(false, |status| status.success())
}

pub fn detect(using: &Option<(String, String)>) -> Result<Toolchain, String> {
    if let Some((name, version)) = using {
        let (family, base) = match name.as_str() {
            "g++" | "gcc" => (Family::Gnu, "g++"),
            "clang" | "clang++" => (Family::Clang, "clang++"),
            other => {
                return Err(format!(
                    "Unknown compiler '{}'. Use g++, gcc or clang.",
                    other
                ))
            }
        };
        let program = if version.is_empty() || version == "auto" {
            base.to_string()
        } else {
            format!("{}-{}", base, version)
        };
        if !available(&program, "--version") {
            return Err(format!("Compiler '{}' was not found on this system.", program));
        }
        return Ok(Toolchain { family, program });
    }
    let mut candidates = vec![
        ("g++", Family::Gnu, "--version"),
        ("clang++", Family::Clang, "--version"),
        ("c++", Family::Gnu, "--version"),
    ];
    if cfg!(windows) {
        candidates.push(("cl", Family::Msvc, "/?"));
    }
    for (program, family, probe) in candidates {
        if available(program, probe) {
            return Ok(Toolchain {
                family,
                program: program.to_string(),
            });
        }
    }
    Err("No C++ compiler was found. Install g++, clang++ or MSVC, or use -cpp to only emit C++.".to_string())
}

fn msvc_optimization(level: &str) -> &'static str {
    match level {
        "0" => "/Od",
        "3" => "/Ox",
        "1" | "s" => "/O1",
        _ => "/O2",
    }
}

/// Flags that let the linker discard everything the program never uses.
/// They only apply when linking, so the emitted assembly stays readable.
fn gnu_size_flags(optimization: &str) -> Vec<String> {
    let mut flags: Vec<String> = vec![
        "-ffunction-sections".into(),
        "-fdata-sections".into(),
    ];
    if cfg!(target_os = "macos") {
        flags.push("-Wl,-dead_strip".into());
        return flags;
    }
    flags.push("-Wl,--gc-sections".into());
    flags.push("-Wl,--as-needed".into());
    if cfg!(target_os = "linux") {
        flags.push("-Wl,--build-id=none".into());
        flags.push("-Wl,--hash-style=gnu".into());
    }
    // Strip symbols, except at -O0 where the person is probably debugging.
    if optimization != "0" {
        flags.push("-s".into());
    }
    flags
}

fn arguments(tool: &Toolchain, request: &BuildRequest, assembly: bool) -> Vec<String> {
    let source = request.source.to_string_lossy().to_string();
    let output = request.output.to_string_lossy().to_string();
    match tool.family {
        Family::Gnu | Family::Clang => {
            let mut args = vec![
                "-std=c++17".to_string(),
                format!("-O{}", request.optimization),
                "-fno-ident".to_string(),
            ];
            match (&request.assembly, assembly) {
                (Some(path), true) => {
                    args.push("-S".to_string());
                    args.push("-o".to_string());
                    args.push(path.to_string_lossy().to_string());
                }
                _ => {
                    args.extend(gnu_size_flags(request.optimization));
                    args.push("-o".to_string());
                    args.push(output);
                }
            }
            args.push(source);
            args
        }
        Family::Msvc => {
            let mut args = vec![
                "/nologo".to_string(),
                "/std:c++17".to_string(),
                "/EHsc".to_string(),
                msvc_optimization(request.optimization).to_string(),
            ];
            match (&request.assembly, assembly) {
                (Some(path), true) => {
                    // Without /Fo, MSVC drops a stray .obj in the current directory.
                    let object = path.with_extension("obj");
                    args.push("/c".to_string());
                    args.push("/FAs".to_string());
                    args.push(format!("/Fa{}", path.to_string_lossy()));
                    args.push(format!("/Fo{}", object.to_string_lossy()));
                    args.push(source);
                }
                _ => {
                    args.push("/Gy".to_string()); // function-level linking
                    args.push("/Gw".to_string()); // globals in COMDATs
                    args.push(format!("/Fe:{}", output));
                    args.push(source);
                    // Linker options must come after the source file.
                    args.push("/link".to_string());
                    args.push("/OPT:REF".to_string());
                    args.push("/OPT:ICF".to_string());
                }
            }
            args
        }
    }
}
