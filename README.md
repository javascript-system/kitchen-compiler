# Kitchen

Kitchen is a programming language designed to be **friendly at the start**, without giving up **advanced typing** and **advanced memory protection**.

It takes a few different paths from traditional programming languages, and its compiler (`kc`) can:

- **compile** your program to a native executable for your machine (default);
- **transpile** it to **C++** (`-cpp`);
- **emit assembly** (`--asm`).

> [!WARNING]
> **Version 0.1.0:** The language is still in its early days and is **not ideal for serious projects yet**. Not everything we plan to deliver is ready, especially memory safety, which is not yet at the level we want it to be. Things may change or break between versions. Use it to learn, test, and experiment.

## Requirements

- [Rust](https://rustup.rs) (includes `cargo`)
- A C++17 compiler: `g++`, `clang++`, or MSVC (`cl`)

Installing a C++ compiler:

| System | How to install |
| --- | --- |
| Linux (Debian/Ubuntu) | `sudo apt install build-essential` |
| macOS | `xcode-select --install` |
| Windows | [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with the "Desktop development with C++" workload (and use the **Developer PowerShell**), or MinGW/MSYS2 with `g++` |

## Building

```sh
git clone https://github.com/javascript-system/kitchen-compiler.git kitchen-compiler
cd kitchen-compiler
cargo build --release
```

The executable is created at `target/release/kc` (`kc.exe` on Windows).

## Installing globally

`kc` needs to find the `sys_modules` folder (the standard library). It looks **next to the executable** first, so the simplest way is to install both in one folder and add that folder to your `PATH`.

### Linux and macOS

```sh
mkdir -p ~/.kitchen
cp target/release/kc ~/.kitchen/
cp -r sys_modules ~/.kitchen/

# Linux (bash)
echo 'export PATH="$HOME/.kitchen:$PATH"' >> ~/.bashrc

# macOS (zsh)
echo 'export PATH="$HOME/.kitchen:$PATH"' >> ~/.zshrc
```

Open a new terminal and check with `kc --version`.

### Windows (PowerShell)

```powershell
New-Item -ItemType Directory -Force "$env:USERPROFILE\.kitchen"
Copy-Item target\release\kc.exe "$env:USERPROFILE\.kitchen\"
Copy-Item -Recurse sys_modules "$env:USERPROFILE\.kitchen\"

$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
[Environment]::SetEnvironmentVariable("Path", "$userPath;$env:USERPROFILE\.kitchen", "User")
```

Close and reopen the terminal, then check with `kc --version`.

> [!NOTE]
> To update, run `cargo build --release` again and copy `kc` (and `sys_modules`, if it changed) into the install folder.

## Your first program

Create a file called `hello.k`:

```rust
use <cli>

main func {
    cli::println("Hello, world!");
    ends;
}
```

Compile and run it:

```sh
kc hello.k -o hello
./hello # on Windows: hello.exe
```

## Compiler options

```text
kc <file.k> [OPTIONS]

  -o <path>               Output executable path (default: ./<name>)
  -cpp                    Keep the generated C++ file next to the output
  --asm                   Also emit assembly (.s) next to the output
  -O0 | -O1 | -O2 | -O3 | -Os
                          Optimization level (default: -O2)
  --using <compiler> <ver>
                          Force a compiler: g++, gcc or clang (version or 'auto')
  --verbose               Print every stage and the C++ compiler output
  -v, --version           Print the compiler version
  -h, --help              Print the help message
```

## What's coming

In development:

- 📖 **Documentation website**
- 🧩 **VS Code extension**
- ⚡ **Language features**

Maybe in the future:

- 🧪 An online **playground**

## License

Licensed under the Apache License, Version 2.0. See the [LICENSE](LICENSE) file for details.
