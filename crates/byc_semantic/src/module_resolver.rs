// byc_semantic::module_resolver — Module resolution for imports
//
// Resolves `import X`, `from X import Y`, and relative `~X` imports
// by finding and parsing the corresponding .by files.
//
// Module path resolution rules:
//   - Dots in module names map to directory separators:
//     `import utils.helpers` → `utils/helpers.by`
//   - Relative `~` prefix resolves relative to the source file's directory
//   - Absolute search resolves against search_paths
//   - Public declarations (no `_`/`__` prefix) are returned for `import X`
//   - Imports expose public declarations only

use byc_core::ast::{Decl, Program, Visibility};
use byc_frontend::lexer::Lexer;
use byc_frontend::parser::Parser;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// A resolved module with its declarations.
pub struct ResolvedModule {
    pub name: String,
    pub program: Program,
    pub path: PathBuf,
}

/// Resolves import declarations by finding and parsing .by files.
pub struct ModuleResolver {
    /// Search paths for module resolution (used by absolute imports).
    pub search_paths: Vec<PathBuf>,
    /// Cache of already resolved modules (name -> module).
    pub cache: HashMap<String, ResolvedModule>,
    /// Directory of the source file being compiled (for relative `~` imports).
    pub source_dir: Option<PathBuf>,
}

impl ModuleResolver {
    pub fn new() -> Self {
        Self {
            search_paths: Vec::new(),
            cache: HashMap::new(),
            source_dir: None,
        }
    }

    /// Set the source file directory for relative imports.
    pub fn set_source_dir(&mut self, dir: PathBuf) {
        self.source_dir = Some(dir);
    }

    /// Add a directory to search for modules.
    pub fn add_search_path(&mut self, path: PathBuf) {
        if !self.search_paths.contains(&path) {
            self.search_paths.push(path);
        }
    }

    /// Resolve an `import X` declaration.
    /// `relative` indicates whether this is a `~` relative import.
    /// Returns the parsed module and its declarations.
    pub fn resolve_import(
        &mut self,
        module_name: &str,
        relative: bool,
    ) -> Result<&ResolvedModule, String> {
        // Build a unique cache key that includes whether it was relative
        let cache_key = format!("{}{}", if relative { "~" } else { "" }, module_name);
        if self.cache.contains_key(&cache_key) {
            return Ok(self.cache.get(&cache_key).unwrap());
        }

        let path = self.find_module_file(module_name, relative)?;
        let source = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read module '{}': {}", module_name, e))?;

        let mut lexer = Lexer::new(&source);
        let tokens = lexer.tokenize();
        let mut parser = Parser::new(tokens);
        let program = parser
            .parse()
            .map_err(|e| format!("parse error in module '{}': {}", module_name, e))?;

        let module = ResolvedModule {
            name: module_name.to_string(),
            program,
            path,
        };
        self.cache.insert(cache_key.clone(), module);
        Ok(self.cache.get(&cache_key).unwrap())
    }

    /// Find a module file, using dotted path resolution.
    /// - `relative=true`: resolve relative to source_dir
    /// - `relative=false`: resolve against search_paths
    ///   Dots in module_name are converted to directory separators.
    fn find_module_file(&self, module_name: &str, relative: bool) -> Result<PathBuf, String> {
        // Convert dots to directory separators
        let path_str = module_name.replace('.', "/");
        let file_name = format!("{}.by", path_str);

        if relative {
            // Resolve relative to source file directory
            if let Some(ref source_dir) = self.source_dir {
                let candidate = source_dir.join(&file_name);
                if candidate.exists() {
                    return Ok(candidate);
                }
                return Err(format!(
                    "relative module '{}' not found at {:?}",
                    module_name,
                    source_dir.join(&file_name)
                ));
            }
            return Err("no source directory set for relative import".to_string());
        }

        // Resolve against search paths
        for search_path in &self.search_paths {
            // Try <name>.by
            let candidate = search_path.join(&file_name);
            if candidate.exists() {
                return Ok(candidate);
            }
            // Try <name>/lib.by for directory-based packages
            let dir_candidate = search_path.join(&path_str).join("lib.by");
            if dir_candidate.exists() {
                return Ok(dir_candidate);
            }
            // Try packages/<name>/src/lib.by
            let src_candidate = search_path.join(&path_str).join("src").join("lib.by");
            if src_candidate.exists() {
                return Ok(src_candidate);
            }
            // Try packages/<name>/src/<file> for submodules
            if path_str.contains('/') {
                if let Some(parent) = PathBuf::from(&path_str).parent()
                    && let Some(file) = PathBuf::from(&path_str).file_name()
                {
                    let src_candidate = search_path
                        .join(parent)
                        .join("src")
                        .join(file)
                        .with_extension("by");
                    if src_candidate.exists() {
                        return Ok(src_candidate);
                    }
                }
                // Fallback: try <search_path>/<path>/lib.by
                let dir_candidate = search_path.join(&path_str).join("lib.by");
                if dir_candidate.exists() {
                    return Ok(dir_candidate);
                }
            }
        }
        Err(format!(
            "module '{}' not found in search paths",
            module_name
        ))
    }

    /// Check if a declaration name is public (no `_` or `__` prefix).
    fn is_public(name: &str) -> bool {
        !name.starts_with('_')
    }

    /// Get public declarations from a module (for `import X` — only public names).
    /// Private (`__`) and protected (`_`) names are excluded.
    pub fn get_module_declarations(
        &mut self,
        module_name: &str,
        relative: bool,
    ) -> Result<Vec<Decl>, String> {
        let module = self.resolve_import(module_name, relative)?;
        let decls: Vec<Decl> = module
            .program
            .declarations
            .iter()
            .filter(|decl| {
                let name = match decl {
                    Decl::Function(f) => &f.name,
                    Decl::Variable(v) => &v.name,
                    Decl::Constant(c) => &c.name,
                    Decl::Class(c) => &c.name,
                    Decl::AbstractClass(c) => &c.name,
                    Decl::Struct(s) => &s.name,
                    Decl::Enum(e) => &e.name,
                    Decl::Contract(c) => &c.name,
                    Decl::TypeAlias(t) => &t.name,
                    Decl::Link(_, _) => return false,
                    Decl::Use(_) | Decl::Import(_) | Decl::FromImport(_) => return false,
                    Decl::Expression(_) => return false,
                };
                Self::is_public(name)
                    && !matches!(decl, Decl::Function(f) if f.visibility != Visibility::Public)
            })
            .cloned()
            .collect();
        Ok(decls)
    }

    /// Get a specific declaration from a module (for `from X import Y`).
    /// Only public names (without an underscore prefix) may be imported.
    pub fn get_imported_declaration(
        &mut self,
        module_name: &str,
        name: &str,
        relative: bool,
    ) -> Result<Decl, String> {
        let module = self.resolve_import(module_name, relative)?;
        for decl in &module.program.declarations {
            let decl_name = match decl {
                Decl::Function(f) => &f.name,
                Decl::Variable(v) => &v.name,
                Decl::Constant(c) => &c.name,
                Decl::Class(c) => &c.name,
                Decl::AbstractClass(c) => &c.name,
                Decl::Struct(s) => &s.name,
                Decl::Enum(e) => &e.name,
                Decl::Contract(c) => &c.name,
                Decl::TypeAlias(t) => &t.name,
                Decl::Link(_, _) => continue,
                Decl::Use(_) | Decl::Import(_) | Decl::FromImport(_) => continue,
                Decl::Expression(_) => continue,
            };
            if decl_name == name {
                let public = Self::is_public(name)
                    && !matches!(decl, Decl::Function(f) if f.visibility != Visibility::Public);
                if !public {
                    return Err(format!("'{}' is not public and cannot be imported", name));
                }
                return Ok(decl.clone());
            }
        }
        Err(format!("'{}' not found in module '{}'", name, module_name))
    }
}

impl Default for ModuleResolver {
    fn default() -> Self {
        Self::new()
    }
}
