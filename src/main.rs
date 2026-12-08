mod ast;
mod cc;
mod codegen;
mod diagnostics;
mod lexer;
mod modules;
mod parser;
mod sema;

use diagnostics::{Diagnostics, SourceMap};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Kitchen Lang compiler

USAGE:
    kc <file.k> [OPTIONS]

OPTIONS:
    -o <path>                      Output executable path (default: ./<name>)
    -cpp                           Keep the generated C++ file next to the output
    --asm                          Also emit assembly (.s) next to the output
    -ib                            Ignore Binary: emit only the --asm and/or -cpp files,
                                   without building the executable (needs --asm or -cpp)
    -O0 | -O1 | -O2 | -O3 | -Os    Optimization level (default: -O2)
    --using <compiler> <version>   Force a compiler: g++, gcc or clang (version or 'auto')
    --check                        Run every stage except code generation and the C++ compiler
    --verbose                      Print every compilation stage and compiler logs
    -v, --version                  Print the compiler version
    -h, --help, help               Print this message

Chetoo is thrilled you installed Kitchen! Now let's turn cold pizza into hot code.
";

struct Options {
    input: PathBuf,
    output: Option<PathBuf>,
    keep_cpp: bool,
    emit_asm: bool,
    ignore_binary: bool,
    optimization: String,
    verbose: bool,
    check: bool,
    using: Option<(String, String)>,
}

enum Action {
    Help,
    Version,
    Build(Options),
}

fn parse_args(args: &[String]) -> Result<Action, String> {
    let mut input: Option<PathBuf> = None;
    let mut output = None;
    let mut keep_cpp = false;
    let mut emit_asm = false;
    let mut ignore_binary = false;
    let mut optimization = "2".to_string();
    let mut verbose = false;
    let mut check = false;
    let mut using = None;
    let mut index = 0;
    if args.is_empty() {
        return Ok(Action::Help);
    }
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "-h" | "--help" | "help" => return Ok(Action::Help),
            "-v" | "--version" => return Ok(Action::Version),
            "-cpp" => keep_cpp = true,
            "--asm" => emit_asm = true,
            "-ib" => ignore_binary = true,
            "--verbose" => verbose = true,
            "--check" => check = true,
            "-o" => {
                index += 1;
                let value = args.get(index).ok_or("-o requires an output path")?;
                output = Some(PathBuf::from(value));
            }
            "--using" => {
                let compiler = args.get(index + 1);
                let version = args.get(index + 2);
                match (compiler, version) {
                    (Some(compiler), Some(version)) => {
                        using = Some((compiler.clone(), version.clone()));
                        index += 2;
                    }
                    _ => return Err("--using requires a compiler and a version".to_string()),
                }
            }
            level if matches!(level, "-O0" | "-O1" | "-O2" | "-O3" | "-Os") => {
                optimization = level[2..].to_string();
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option '{}'", flag)),
            file => {
                if input.is_some() {
                    return Err(format!("unexpected extra argument '{}'", file));
                }
                input = Some(PathBuf::from(file));
            }
        }
        index += 1;
    }
    let input = input.ok_or("no input file was given")?;
    if ignore_binary && !keep_cpp && !emit_asm {
        return Err("-ib (Ignore Binary) can only be used together with --asm or -cpp".to_string());
    }
    Ok(Action::Build(Options {
        input,
        output,
        keep_cpp,
        emit_asm,
        ignore_binary,
        optimization,
        verbose,
        check,
        using,
    }))
}

fn log(options: &Options, message: &str) {
    if options.verbose {
        eprintln!("[kc] {}", message);
    }
}

fn build(options: &Options) -> Result<(), ()> {
    let color = diagnostics::supports_color();
    let mut sources = SourceMap::default();
    let mut diags = Diagnostics::default();

    log(options, &format!("loading {}", options.input.display()));
    let loaded = modules::load(&options.input, &mut sources, &mut diags);
    let loaded = match loaded {
        Some(loaded) if !diags.has_errors() => loaded,
        _ => {
            diagnostics::print_all(&diags, &sources, color);
            return Err(());
        }
    };

    log(options, &format!("analyzing {} file(s)", loaded.units.len()));
    let analysis = sema::analyze(&loaded.units, &mut diags);
    if !diags.items.is_empty() {
        diagnostics::print_all(&diags, &sources, color);
    }
    if diags.has_errors() {
        return Err(());
    }

    if options.check {
        println!(
            "Checked {}: no errors ({} file(s), {} warning(s))",
            options.input.display(),
            loaded.units.len(),
            diags.warning_count()
        );
        return Ok(());
    }

    log(options, "generating C++");
    let cpp = codegen::generate(&loaded, &analysis);

    let stem = options
        .input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "program".to_string());
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let output = options
        .output
        .clone()
        .unwrap_or_else(|| PathBuf::from(format!("{}{}", stem, suffix)));
    let output_dir = match output.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let cpp_dir = if options.keep_cpp {
        output_dir.clone()
    } else {
        std::env::temp_dir().join(format!("kc-{}", std::process::id()))
    };
    if let Err(error) = std::fs::create_dir_all(&cpp_dir) {
        eprintln!("error: cannot create '{}': {}", cpp_dir.display(), error);
        return Err(());
    }
    let cpp_path = cpp_dir.join(format!("{}.cpp", stem));
    if let Err(error) = std::fs::write(&cpp_path, &cpp) {
        eprintln!("error: cannot write '{}': {}", cpp_path.display(), error);
        return Err(());
    }
    log(options, &format!("wrote {}", cpp_path.display()));

    if options.ignore_binary && !options.emit_asm {
        println!("C++ written to {}", cpp_path.display());
        return Ok(());
    }

    let result = compile(options, &cpp_path, &output, &output_dir, &stem);
    if !options.keep_cpp {
        let _ = std::fs::remove_dir_all(&cpp_dir);
    }
    result
}

fn compile(
    options: &Options,
    cpp_path: &Path,
    output: &Path,
    output_dir: &Path,
    stem: &str,
) -> Result<(), ()> {
    let tool = match cc::detect(&options.using) {
        Ok(tool) => tool,
        Err(message) if options.keep_cpp && options.using.is_none() => {
            println!("C++ written to {} ({})", cpp_path.display(), message);
            return Ok(());
        }
        Err(message) => {
            eprintln!("error: {}", message);
            return Err(());
        }
    };
    let assembly = if options.emit_asm {
        let extension = if tool.family == cc::Family::Msvc { "asm" } else { "s" };
        Some(output_dir.join(format!("{}.{}", stem, extension)))
    } else {
        None
    };
    let request = cc::BuildRequest {
        source: cpp_path,
        output,
        optimization: &options.optimization,
        assembly,
        skip_binary: options.ignore_binary,
        verbose: options.verbose,
    };
    log(options, &format!("compiling with {}", tool.program));
    match cc::build(&tool, &request) {
        Ok(()) => {
            match (&request.assembly, options.ignore_binary) {
                (Some(path), true) => println!("Assembly written to {}", path.display()),
                _ => println!("Built {}", output.display()),
            }
            Ok(())
        }
        Err(message) => {
            eprintln!("error: {}", message);
            Err(())
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(Action::Help) => {
            print!("{}", HELP);
            ExitCode::SUCCESS
        }
        Ok(Action::Version) => {
            println!("kc {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Action::Build(options)) => match build(&options) {
            Ok(()) => ExitCode::SUCCESS,
            Err(()) => ExitCode::FAILURE,
        },
        Err(message) => {
            eprintln!("error: {}\n\nRun 'kc --help' for usage.", message);
            ExitCode::FAILURE
        }
    }
}
