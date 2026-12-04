use crate::ast::*;
use crate::diagnostics::{codes, Diagnostics, Origin, SourceMap, Span};
use crate::lexer;
use crate::parser;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub enum UnitKind {
    Main,
    Module(String),
    Resource,
    Sys {
        name: String,
        expose: Vec<String>,
        mutates: Vec<String>,
    },
}

pub struct ImportRef {
    pub unit: usize,
    pub kind: DirectiveKind,
    pub getting: Option<Vec<Import>>,
    pub span: Span,
}

pub struct Unit {
    pub file: usize,
    pub stem: String,
    pub kind: UnitKind,
    pub program: Program,
    pub imports: Vec<ImportRef>,
}

pub struct Native {
    pub name: String,
    pub source: String,
}

pub struct Loaded {
    pub units: Vec<Unit>,
    pub natives: Vec<Native>,
    pub includes: Vec<String>,
}

struct Manifest {
    cpp: String,
    include: Vec<String>,
    expose: Vec<String>,
    mutates: Vec<String>,
}

struct Loader<'a> {
    sources: &'a mut SourceMap,
    diags: &'a mut Diagnostics,
    units: Vec<Unit>,
    index: HashMap<String, usize>,
    stack: Vec<(String, String)>,
    natives: Vec<Native>,
    includes: Vec<String>,
    main_dir: PathBuf,
    sys_roots: Vec<PathBuf>,
}

pub fn load(entry: &Path, sources: &mut SourceMap, diags: &mut Diagnostics) -> Option<Loaded> {
    let main_dir = match entry.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let mut loader = Loader {
        sources,
        diags,
        units: Vec::new(),
        index: HashMap::new(),
        stack: Vec::new(),
        natives: Vec::new(),
        includes: Vec::new(),
        main_dir,
        sys_roots: sys_roots(),
    };
    let display = entry.to_string_lossy().to_string();
    let entry_index = loader.load_user(entry, display, true, None)?;
    loader.validate(entry_index)?;
    Some(Loaded {
        units: loader.units,
        natives: loader.natives,
        includes: loader.includes,
    })
}

fn sys_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.join("sys_modules"));
        }
    }
    roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("sys_modules"));
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.join("sys_modules"));
    }
    roots
}

fn unquote(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        Ok(value[1..value.len() - 1].to_string())
    } else {
        Err(format!("expected a quoted string, found '{}'", value))
    }
}

fn string_list(value: &str) -> Result<Vec<String>, String> {
    let value = value.trim();
    if !(value.starts_with('[') && value.ends_with(']')) {
        return Err(format!("expected a list such as [\"a\", \"b\"], found '{}'", value));
    }
    value[1..value.len() - 1]
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(unquote)
        .collect()
}

fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut cpp = None;
    let mut include = Vec::new();
    let mut expose = Vec::new();
    let mut mutates = Vec::new();
    for (number, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {}: expected 'key = value'", number + 1));
        };
        let result = match key.trim() {
            "cpp" => unquote(value).map(|v| cpp = Some(v)),
            "include" => string_list(value).map(|v| include = v),
            "expose" => string_list(value).map(|v| expose = v),
            "mutates" => string_list(value).map(|v| mutates = v),
            other => Err(format!("unknown key '{}'", other)),
        };
        result.map_err(|message| format!("line {}: {}", number + 1, message))?;
    }
    let cpp = cpp.ok_or_else(|| "missing required key 'cpp'".to_string())?;
    Ok(Manifest {
        cpp,
        include,
        expose,
        mutates,
    })
}

impl<'a> Loader<'a> {
    fn load_user(
        &mut self,
        path: &Path,
        display: String,
        entry: bool,
        at: Option<(usize, Span)>,
    ) -> Option<usize> {
        let key = fs::canonicalize(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_string();
        if let Some(&index) = self.index.get(&key) {
            return Some(index);
        }
        if let Some(position) = self.stack.iter().position(|(known, _)| *known == key) {
            let mut chain: Vec<String> = self.stack[position..]
                .iter()
                .map(|(_, name)| name.clone())
                .collect();
            chain.push(display);
            let (file, span) = at?;
            self.diags.error(
                file,
                span,
                codes::CIRCULAR_DEPENDENCY,
                format!("Circular dependency detected: {}.", chain.join(" -> ")),
                "Break the cycle by moving shared code into a third file.",
            );
            return None;
        }
        let origin = if entry { Origin::Main } else { Origin::Module };
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                let (file, span) = match at {
                    Some(pair) => pair,
                    None => (
                        self.sources.add(display.clone(), String::new(), origin),
                        Span::new(1, 1, 1),
                    ),
                };
                self.diags.error(
                    file,
                    span,
                    codes::FILE_NOT_FOUND,
                    format!("Cannot read '{}': {}.", display, error),
                    "Import paths are relative to the main file.",
                );
                return None;
            }
        };
        let file = self.sources.add(display.clone(), text.clone(), origin);
        let tokens = lexer::tokenize(&text, file, self.diags)?;
        let program = parser::parse(tokens, file, false, self.diags)?;
        if !entry {
            if let Some(setting) = &program.settings.max_call_depth {
                self.diags.error(
                    file,
                    setting.span,
                    codes::INVALID_SETTING,
                    format!("'{}' can only be set in the main file.", MAX_CALL_DEPTH_SETTING),
                    "Remove it from this file; the limit applies to the whole program.",
                );
                return None;
            }
        }
        self.stack.push((key.clone(), display));
        let imports = self.resolve_imports(&program, file, entry);
        self.stack.pop();
        let imports = imports?;
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let kind = self.classify(&program, file, &stem, entry)?;
        self.units.push(Unit {
            file,
            stem,
            kind,
            program,
            imports,
        });
        self.index.insert(key, self.units.len() - 1);
        Some(self.units.len() - 1)
    }

    fn classify(
        &mut self,
        program: &Program,
        file: usize,
        stem: &str,
        entry: bool,
    ) -> Option<UnitKind> {
        if entry {
            return Some(UnitKind::Main);
        }
        let main_module = program.items.iter().find_map(|item| match &item.kind {
            ItemKind::Module(module) if module.is_main => Some((module.name.clone(), item.span)),
            _ => None,
        });
        let give = program.items.iter().find(|item| item.give).map(|i| i.span);
        match (main_module, give) {
            (Some(_), Some(span)) => {
                self.diags.error(
                    file,
                    span,
                    codes::GIVE_IN_MODULE,
                    "'give' is not allowed in a file that defines a 'main module'.",
                    "Remove 'give' or turn the file into a resource.",
                );
                None
            }
            (Some((name, span)), None) => {
                if name != stem {
                    self.diags.error(
                        file,
                        span,
                        codes::MODULE_NAME_MISMATCH,
                        format!(
                            "The main module '{}' must have the same name as its file '{}'.",
                            name, stem
                        ),
                        "Rename the module or the file.",
                    );
                    return None;
                }
                Some(UnitKind::Module(name))
            }
            (None, Some(_)) => Some(UnitKind::Resource),
            (None, None) => {
                self.diags.error(
                    file,
                    Span::new(1, 1, 1),
                    codes::INVALID_FILE_KIND,
                    "Imported file is neither a module nor a resource.",
                    "Declare a 'main module' or export items with 'give'.",
                );
                None
            }
        }
    }

    fn resolve_imports(
        &mut self,
        program: &Program,
        file: usize,
        entry: bool,
    ) -> Option<Vec<ImportRef>> {
        let mut imports = Vec::new();
        let mut ok = true;
        for directive in &program.directives {
            if entry && directive.kind == DirectiveKind::Require {
                self.diags.error(
                    file,
                    directive.span,
                    codes::INVALID_REQUIRE,
                    "'require' cannot be used in the main file.",
                    "Use 'use' instead.",
                );
                ok = false;
                continue;
            }
            let unit = match &directive.target {
                Target::System(name) => self.load_sys(name, file, directive.span),
                Target::File(path) => {
                    let full = self.main_dir.join(path);
                    let display = path.trim_start_matches("./").to_string();
                    self.load_user(&full, display, false, Some((file, directive.span)))
                }
            };
            match unit {
                Some(unit) => imports.push(ImportRef {
                    unit,
                    kind: directive.kind,
                    getting: directive.getting.clone(),
                    span: directive.span,
                }),
                None => ok = false,
            }
        }
        if ok {
            Some(imports)
        } else {
            None
        }
    }

    fn load_sys(&mut self, name: &str, file: usize, span: Span) -> Option<usize> {
        let key = format!("sys:{}", name);
        if let Some(&index) = self.index.get(&key) {
            return Some(index);
        }
        let found = self
            .sys_roots
            .iter()
            .map(|root| root.join(name))
            .find(|dir| dir.join("module.toml").is_file());
        let Some(dir) = found else {
            let searched: Vec<String> = self
                .sys_roots
                .iter()
                .map(|root| root.join(name).to_string_lossy().to_string())
                .collect();
            self.diags.error(
                file,
                span,
                codes::UNKNOWN_SYS_MODULE,
                format!("System module '{}' was not found.", name),
                &format!("Searched in: {}", searched.join(", ")),
            );
            return None;
        };
        let manifest_text = fs::read_to_string(dir.join("module.toml")).ok()?;
        let manifest_file = self.sources.add(
            format!("sys_modules/{}/module.toml", name),
            manifest_text.clone(),
            Origin::System,
        );
        let manifest = match parse_manifest(&manifest_text) {
            Ok(manifest) => manifest,
            Err(message) => {
                self.manifest_error(manifest_file, &message);
                return None;
            }
        };
        let cpp_source = match fs::read_to_string(dir.join(&manifest.cpp)) {
            Ok(text) => text,
            Err(error) => {
                let message = format!("cannot read '{}': {}", manifest.cpp, error);
                self.manifest_error(manifest_file, &message);
                return None;
            }
        };
        for (position, exposed) in manifest.expose.iter().enumerate() {
            if manifest.expose[..position].contains(exposed) {
                let message = format!("'{}' is exposed more than once", exposed);
                self.manifest_error(manifest_file, &message);
                return None;
            }
            if !cpp_source.contains(&format!("{}(", exposed)) {
                let message = format!("exposed function '{}' is not defined in '{}'", exposed, manifest.cpp);
                self.manifest_error(manifest_file, &message);
                return None;
            }
        }
        let index_path = dir.join("index.k");
        let index_text = match fs::read_to_string(&index_path) {
            Ok(text) => text,
            Err(error) => {
                let message = format!("cannot read 'index.k': {}", error);
                self.manifest_error(manifest_file, &message);
                return None;
            }
        };
        let index_file = self.sources.add(
            format!("sys_modules/{}/index.k", name),
            index_text.clone(),
            Origin::System,
        );
        let tokens = lexer::tokenize(&index_text, index_file, self.diags)?;
        let program = parser::parse(tokens, index_file, true, self.diags)?;
        let declared = program.items.iter().find_map(|item| match &item.kind {
            ItemKind::Module(module) if module.is_main => Some(module.name.clone()),
            _ => None,
        });
        if declared.as_deref() != Some(name) {
            self.diags.error(
                index_file,
                Span::new(1, 1, 1),
                codes::MODULE_NAME_MISMATCH,
                format!("'index.k' must declare 'main module {}'.", name),
                "",
            );
            return None;
        }
        let declared_names: Vec<String> = program
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                ItemKind::Module(module) if module.is_main => Some(module),
                _ => None,
            })
            .flat_map(|module| {
                module
                    .funcs
                    .iter()
                    .filter_map(|func| func.name.clone())
                    .chain(module.recipes.iter().map(|recipe| recipe.name.clone()))
            })
            .collect();
        for mutated in &manifest.mutates {
            if !declared_names.contains(mutated) {
                let message = format!(
                    "'mutates' lists '{}', which module '{}' does not declare",
                    mutated, name
                );
                self.manifest_error(manifest_file, &message);
                return None;
            }
        }
        self.stack.push((key.clone(), format!("<{}>", name)));
        let imports = self.resolve_imports(&program, index_file, false);
        self.stack.pop();
        let imports = imports?;
        for include in manifest.include {
            if !self.includes.contains(&include) {
                self.includes.push(include);
            }
        }
        self.natives.push(Native {
            name: name.to_string(),
            source: cpp_source,
        });
        self.units.push(Unit {
            file: index_file,
            stem: name.to_string(),
            kind: UnitKind::Sys {
                name: name.to_string(),
                expose: manifest.expose,
                mutates: manifest.mutates,
            },
            program,
            imports,
        });
        self.index.insert(key, self.units.len() - 1);
        Some(self.units.len() - 1)
    }

    fn manifest_error(&mut self, file: usize, message: &str) {
        self.diags.error(
            file,
            Span::new(1, 1, 1),
            codes::INVALID_MANIFEST,
            format!("Invalid module manifest: {}.", message),
            "",
        );
    }

    fn validate(&mut self, entry_index: usize) -> Option<()> {
        let mut ok = true;
        let main_uses: Vec<usize> = self.units[entry_index]
            .imports
            .iter()
            .filter(|import| import.kind == DirectiveKind::Use)
            .map(|import| import.unit)
            .collect();
        let mut missing = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();
        for (index, unit) in self.units.iter().enumerate() {
            if index != entry_index {
                for import in &unit.imports {
                    if import.kind == DirectiveKind::Require && !main_uses.contains(&import.unit) {
                        let target = self.units[import.unit].stem.clone();
                        missing.push((unit.file, import.span, unit.stem.clone(), target));
                    }
                }
            }
            let module_name = match &unit.kind {
                UnitKind::Module(name) => Some(name.clone()),
                UnitKind::Sys { name, .. } => Some(name.clone()),
                _ => None,
            };
            if let Some(name) = module_name {
                if seen.insert(name.clone(), index).is_some() {
                    self.diags.error(
                        unit.file,
                        Span::new(1, 1, 1),
                        codes::MODULE_CONFLICT,
                        format!("Module name '{}' conflicts with another imported module.", name),
                        "Rename one of the modules.",
                    );
                    ok = false;
                }
            }
        }
        for (file, span, owner, target) in missing {
            self.diags.error(
                file,
                span,
                codes::MISSING_REQUIRED_USE,
                format!(
                    "'{}' requires '{}', but the main file does not import it.",
                    owner, target
                ),
                "Add the matching 'use' directive to the main file.",
            );
            ok = false;
        }
        if ok {
            Some(())
        } else {
            None
        }
    }
}
