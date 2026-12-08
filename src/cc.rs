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

fn arguments(tool: &Toolchain, request: &BuildRequest, assembly: bool) -> Vec<String> {
    let source = request.source.to_string_lossy().to_string();
    let output = request.output.to_string_lossy().to_string();
    match tool.family {
        Family::Gnu | Family::Clang => {
            let mut args = vec![
                "-std=c++17".to_string(),
                format!("-O{}", request.optimization),
            ];
            match (&request.assembly, assembly) {
                (Some(path), true) => {
                    args.push("-S".to_string());
                    args.push("-o".to_string());
                    args.push(path.to_string_lossy().to_string());
                }
                _ => {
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
                }
                _ => args.push(format!("/Fe:{}", output)),
            }
            args.push(source);
            args
        }
    }
}

fn run(tool: &Toolchain, args: &[String], request: &BuildRequest) -> Result<(), String> {
    if request.verbose {
        eprintln!("[kc] {} {}", tool.program, args.join(" "));
    }
    let result = Command::new(&tool.program)
        .args(args)
        .output()
        .map_err(|error| format!("Could not run '{}': {}.", tool.program, error))?;
    if result.status.success() {
        return Ok(());
    }
    let file_name = request
        .source
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut message = format!("Failed to compile {} with {}.", file_name, tool.program);
    if request.verbose {
        message.push_str(&format!(
            "\n{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        ));
    } else {
        message.push_str("\nRun again with --verbose to see the compiler output.");
    }
    Err(message)
}

pub fn build(tool: &Toolchain, request: &BuildRequest) -> Result<(), String> {
    if !request.skip_binary {
        run(tool, &arguments(tool, request, false), request)?;
    }
    if request.assembly.is_some() {
        run(tool, &arguments(tool, request, true), request)?;
    }
    Ok(())
}
