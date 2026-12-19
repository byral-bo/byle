use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Linker {
    target_triple: Option<String>,
}

impl Default for Linker {
    fn default() -> Self {
        Self::new()
    }
}

impl Linker {
    pub fn new() -> Self {
        Self {
            target_triple: None,
        }
    }

    pub fn new_with_target(target: &str) -> Self {
        Self {
            target_triple: Some(target.to_string()),
        }
    }

    fn is_target(&self, suffix: &str) -> bool {
        self.target_triple
            .as_ref()
            .is_some_and(|t| t.contains(suffix))
    }

    fn is_freestanding(&self) -> bool {
        self.target_triple.as_deref() == Some("freestanding")
    }

    fn needs_unix_math_library(&self) -> bool {
        let wasm = self.is_target("wasm32") || self.is_target("wasm64");
        let windows = self.is_target("windows")
            || self.is_target("win32")
            || (self.target_triple.is_none() && cfg!(target_os = "windows"));
        !wasm && !windows
    }

    fn linker_cmd(&self) -> Command {
        let host_os = std::env::consts::OS;

        // Zig's compiler driver supplies a target-aware linker and sysroot for
        // cross builds. Prefer it over host clang, which cannot infer the
        // target from an LLVM object file.
        if let Some(triple) = self.target_triple.as_deref()
            && !self.is_freestanding()
            && self.is_target("linux")
            && let Some(zig_triple) = zig_target_triple(triple)
            && Command::new("zig")
                .arg("version")
                .output()
                .is_ok_and(|output| output.status.success())
        {
            let mut command = Command::new("zig");
            command.arg("cc").arg("-target").arg(zig_triple);
            return command;
        }

        // Freestanding: use native host linker (clang or cc)
        if self.is_freestanding() {
            if Command::new("clang").arg("--version").output().is_ok() {
                return Command::new("clang");
            }
            if Command::new("cc").arg("--version").output().is_ok() {
                return Command::new("cc");
            }
            // Fallback to ld (may need manual linking)
            return Command::new("ld");
        }

        // Cross-compilation: use appropriate linker based on target
        if self.is_target("windows") || self.is_target("win32") {
            if self
                .target_triple
                .as_deref()
                .is_some_and(|triple| triple.contains("windows-gnu"))
            {
                return Command::new("x86_64-w64-mingw32-gcc");
            }
            if Command::new("clang").arg("--version").output().is_ok() {
                return Command::new("clang");
            }
            if Command::new("lld-link.exe")
                .arg("--version")
                .output()
                .is_ok()
            {
                return Command::new("lld-link.exe");
            }
            return Command::new("link.exe");
        }
        if self.is_target("linux") || self.is_target("unknown-linux") {
            // For cross-compilation: try <target>-gcc (e.g. aarch64-linux-gnu-gcc)
            if let Some(triple) = &self.target_triple {
                let candidates = if triple.starts_with("x86_64-") {
                    [Some("x86_64-linux-gnu-gcc"), None]
                } else if triple.starts_with("aarch64-") {
                    [Some("aarch64-linux-gnu-gcc"), None]
                } else {
                    [Some("target-linux-gnu-gcc"), None]
                };
                for candidate in candidates.into_iter().flatten() {
                    if Command::new(candidate)
                        .arg("--version")
                        .output()
                        .is_ok_and(|output| output.status.success())
                    {
                        return Command::new(candidate);
                    }
                }
            }
            if Command::new("clang").arg("--version").output().is_ok() {
                return Command::new("clang");
            }
            return Command::new("cc");
        }
        if self.is_target("wasm32") || self.is_target("wasm64") {
            // WASM target: use wasm-ld or clang with wasm triple
            if let Ok(linker) = std::env::var("WASM_LD") {
                return Command::new(linker);
            }
            for candidate in [
                "wasm-ld",
                "wasm-ld-23",
                "wasm-ld-22",
                "wasm-ld-21",
                "wasm-ld-20",
                "wasm-ld-19",
                "wasm-ld-18",
            ] {
                if Command::new(candidate)
                    .arg("--version")
                    .output()
                    .is_ok_and(|output| output.status.success())
                {
                    return Command::new(candidate);
                }
            }
            // Keep the actionable executable name in the eventual spawn error.
            return Command::new("wasm-ld");
        }
        // Default: native host linker
        if host_os == "windows" {
            if Command::new("clang").arg("--version").output().is_ok() {
                Command::new("clang")
            } else if Command::new("lld-link.exe")
                .arg("--version")
                .output()
                .is_ok()
            {
                Command::new("lld-link.exe")
            } else {
                Command::new("link.exe")
            }
        } else if host_os == "macos" {
            Command::new("clang")
        } else {
            if Command::new("clang").arg("--version").output().is_ok() {
                Command::new("clang")
            } else {
                Command::new("cc")
            }
        }
    }

    fn validate_cross_linker(&self) -> Result<(), String> {
        let Some(triple) = self.target_triple.as_deref() else {
            return Ok(());
        };
        if self.is_freestanding() || triple.starts_with("wasm32") || triple.starts_with("wasm64") {
            return Ok(());
        }
        if triple.contains("linux")
            && !matches!(
                triple,
                "x86_64-unknown-linux-gnu" | "aarch64-unknown-linux-gnu"
            )
        {
            return Err(format!(
                "target {triple} is unsupported; verified Linux targets are x86_64-unknown-linux-gnu and aarch64-unknown-linux-gnu"
            ));
        }
        if !is_foreign_target(triple) {
            return Ok(());
        }

        if triple.contains("linux") {
            let zig_available = zig_target_triple(triple).is_some()
                && Command::new("zig")
                    .arg("version")
                    .output()
                    .is_ok_and(|output| output.status.success());
            let gcc = if triple.starts_with("x86_64-") {
                "x86_64-linux-gnu-gcc"
            } else if triple.starts_with("aarch64-") {
                "aarch64-linux-gnu-gcc"
            } else {
                ""
            };
            let gcc_available = !gcc.is_empty()
                && Command::new(gcc)
                    .arg("--version")
                    .output()
                    .is_ok_and(|output| output.status.success());
            if zig_available || gcc_available {
                return Ok(());
            }
            return Err(format!(
                "cross-linking for {triple} requires Zig or a target GCC linker"
            ));
        }

        if triple.contains("windows-gnu") {
            return Err(format!(
                "cross-linking for {triple} requires MinGW GCC and its unwinder; build it on a native Windows runner otherwise"
            ));
        }
        if triple.contains("windows-msvc") {
            return Err(format!(
                "cross-linking for {triple} is not verified; build it on a native Windows MSVC runner"
            ));
        }
        if triple.contains("apple-darwin") && cfg!(target_os = "macos") {
            return Ok(());
        }

        Err(format!(
            "cross-linking for {triple} is not supported on this host"
        ))
    }

    pub fn link(
        &self,
        object_files: &[&Path],
        output: &Path,
        runtime_lib: Option<&Path>,
        release: bool,
        links: &[String],
    ) -> Result<(), String> {
        if object_files.is_empty() {
            return Err("No object files to link".to_string());
        }

        self.validate_cross_linker()?;

        let mut cmd = self.linker_cmd();

        // Freestanding: use _start as entry point instead of main
        // We still link the runtime library (for by_alloc, etc.)
        // The user's _start function replaces C's main as entry point.
        // NOTE: For a true bare-metal kernel, you'd also need -nostdlib -nostartfiles
        // and a bare-metal version of the runtime. That comes in Phase 3.
        if self.is_freestanding() {
            cmd.arg("-e").arg("_start");
        }

        cmd.arg("-o").arg(output);

        if release {
            cmd.arg("-O3");
            if !self.is_target("wasm32") {
                cmd.arg("-flto");
            }
        }

        for obj in object_files {
            cmd.arg(obj);
        }

        if let Some(runtime) = runtime_lib {
            cmd.arg(runtime);
        }

        if self.is_target("linux")
            && self
                .target_triple
                .as_deref()
                .is_some_and(|triple| zig_target_triple(triple).is_some())
            && Command::new("zig")
                .arg("version")
                .output()
                .is_ok_and(|output| output.status.success())
        {
            // Rust staticlibs use the platform unwinder; Zig's Linux driver
            // does not add it when linking a foreign Rust archive implicitly.
            cmd.arg("-lunwind");
        }

        if (self.is_target("macos") || self.is_target("darwin"))
            && let Some(triple) = &self.target_triple
        {
            let arch = if triple.starts_with("aarch64-") || triple.starts_with("arm64-") {
                "arm64"
            } else if triple.starts_with("x86_64-") {
                "x86_64"
            } else {
                return Err(format!("Unsupported macOS target architecture: {triple}"));
            };
            cmd.arg("-arch").arg(arch);
        }

        for link in links {
            if (self.is_target("wasm32") || self.is_target("wasm64")) && link == "c" {
                // `wasm32-unknown-unknown` has no system libc; its runtime is
                // self-contained and compiler intrinsics are supplied by LLVM.
                continue;
            }
            if link.starts_with("-framework ") {
                let framework_name = link.trim_start_matches("-framework ");
                cmd.arg("-framework");
                cmd.arg(framework_name);
            } else if link.starts_with("-L") {
                cmd.arg(link);
            } else {
                cmd.arg(format!("-l{}", link));
            }
        }

        if self.is_target("wasm32") || self.is_target("wasm64") {
            cmd.arg("--no-entry");
            cmd.arg("--export=main");
        } else if self.is_target("windows") || self.is_target("win32") {
            if self
                .target_triple
                .as_deref()
                .is_some_and(|triple| triple.contains("msvc"))
            {
                cmd.arg("-Wl,/NODEFAULTLIB:msvcrt");
            }
            cmd.arg("-lkernel32");
            cmd.arg("-lws2_32");
            cmd.arg("-lbcrypt");
            cmd.arg("-luserenv");
            cmd.arg("-lntdll");
            cmd.arg("-ladvapi32");
            cmd.arg("-lcfgmgr32");
            cmd.arg("-lshlwapi");
            cmd.arg("-liphlpapi");
        }

        // Runtime archives can contain math references even when a particular
        // Byle program does not call the math module. Unix linkers require the
        // math library for both debug and release executables.
        if self.needs_unix_math_library() {
            cmd.arg("-lm");
        }

        // macOS-specific: frameworks and Homebrew paths
        // (also applies to freestanding since we still link the runtime)
        if (self.target_triple.is_none() || self.is_freestanding() || self.is_target("darwin"))
            && std::env::consts::OS == "macos"
        {
            let ver = std::env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| {
                std::process::Command::new("sw_vers")
                    .arg("-productVersion")
                    .output()
                    .ok()
                    .and_then(|o| {
                        if o.status.success() {
                            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                            let parts: Vec<&str> = s.split('.').collect();
                            if parts.len() >= 2 {
                                Some(format!("{}.{}", parts[0], parts[1]))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "26.0".to_string())
            });
            if !ver.is_empty() {
                cmd.arg(format!("-mmacosx-version-min={}", ver));
            }
            cmd.arg("-framework").arg("CoreFoundation");
            let homebrew_paths = [
                "/opt/homebrew/opt/libpq/lib",
                "/opt/homebrew/lib",
                "/usr/local/lib",
            ];
            for p in &homebrew_paths {
                if std::path::Path::new(p).exists() {
                    cmd.arg(format!("-L{}", p));
                    cmd.arg(format!("-Wl,-rpath,{}", p));
                }
            }
        }

        let status = cmd.status().map_err(|e| format!("Linker failed: {}", e))?;

        if !status.success() {
            return Err("Linking failed".to_string());
        }

        Ok(())
    }

    pub fn link_shared(&self, object_files: &[&Path], output: &Path) -> Result<(), String> {
        if object_files.is_empty() {
            return Err("No object files to link".to_string());
        }

        self.validate_cross_linker()?;

        let mut cmd = self.linker_cmd();
        cmd.arg("-shared").arg("-o").arg(output);

        for obj in object_files {
            cmd.arg(obj);
        }

        let status = cmd.status().map_err(|e| format!("Linker failed: {}", e))?;

        if !status.success() {
            return Err("Linking failed".to_string());
        }

        Ok(())
    }

    pub fn verify_output(output: &Path) -> bool {
        output.exists()
    }

    /// Locate the byc_runtime static library.
    ///
    /// Search order:
    /// 1. Relative to the by binary (installed: /usr/local/lib/by/libbyc_runtime.a)
    /// 2. Cargo workspace (debug/release)
    /// 3. Current working directory
    pub fn find_runtime_lib() -> Option<PathBuf> {
        Self::find_runtime_lib_for_target(None)
    }

    /// Locate a runtime archive compatible with the requested compilation target.
    pub fn find_runtime_lib_for_target(target: Option<&str>) -> Option<PathBuf> {
        if target.is_some_and(|triple| triple.contains("wasm32")) {
            let wasm_lib = "libbyc_runtime_wasm.a";
            let mut paths = Vec::new();

            if let Ok(exe_path) = std::env::current_exe()
                && let Some(exe_dir) = exe_path.parent()
            {
                paths.push(exe_dir.join("../lib/wasm").join(wasm_lib));
                paths.push(exe_dir.join(wasm_lib));
            }
            if let Some(root) = workspace_root() {
                paths.push(
                    root.join("target/wasm32-unknown-unknown/debug")
                        .join(wasm_lib),
                );
                paths.push(
                    root.join("target/wasm32-unknown-unknown/release")
                        .join(wasm_lib),
                );
            }
            paths.push(PathBuf::from("./target/wasm32-unknown-unknown/debug").join(wasm_lib));
            paths.push(PathBuf::from("./target/wasm32-unknown-unknown/release").join(wasm_lib));

            return paths.into_iter().find(|path| path.is_file());
        }

        if let Some(runtime_override) = std::env::var_os("BY_RUNTIME_LIB") {
            let path = PathBuf::from(runtime_override);
            return path.is_file().then_some(path);
        }

        if let Some(triple) = target.filter(|triple| *triple != "freestanding") {
            let target_runtime = if triple.contains("windows-msvc") {
                "byc_runtime.lib"
            } else {
                "libbyc_runtime.a"
            };
            let mut target_paths = Vec::new();
            if let Some(root) = workspace_root() {
                target_paths.push(
                    root.join("target")
                        .join(triple)
                        .join("debug")
                        .join(target_runtime),
                );
                target_paths.push(
                    root.join("target")
                        .join(triple)
                        .join("release")
                        .join(target_runtime),
                );
            }
            target_paths.push(
                PathBuf::from("target")
                    .join(triple)
                    .join("debug")
                    .join(target_runtime),
            );
            target_paths.push(
                PathBuf::from("target")
                    .join(triple)
                    .join("release")
                    .join(target_runtime),
            );
            if let Some(path) = target_paths.into_iter().find(|path| path.is_file()) {
                return Some(path);
            }

            if is_foreign_target(triple) {
                return None;
            }
        }

        let runtime_lib = if cfg!(target_os = "windows") {
            "byc_runtime.lib"
        } else {
            "libbyc_runtime.a"
        };

        let mut paths = Vec::new();

        // 1. Relative to the running binary
        if let Ok(exe_path) = std::env::current_exe()
            && let Some(exe_dir) = exe_path.parent()
        {
            // /usr/local/bin/by → /usr/local/lib/libbyc_runtime.a
            paths.push(exe_dir.join("../lib").join(runtime_lib));
            // /usr/local/bin/by → /usr/local/lib/by/libbyc_runtime.a (legacy)
            paths.push(exe_dir.join("../lib/by").join(runtime_lib));
            // Alongside binary
            paths.push(exe_dir.join(runtime_lib));
        }

        // 2. Cargo workspace
        if let Some(root) = workspace_root() {
            paths.push(root.join("target").join("debug").join(runtime_lib));
            paths.push(root.join("target").join("release").join(runtime_lib));
        }

        // 3. Current working directory
        paths.push(PathBuf::from("./target/debug").join(runtime_lib));
        paths.push(PathBuf::from("./target/release").join(runtime_lib));
        paths.push(PathBuf::from(runtime_lib));

        for p in &paths {
            if p.exists() {
                return Some(p.clone());
            }
        }
        None
    }
}

fn is_foreign_target(triple: &str) -> bool {
    let target_arch = if triple.starts_with("aarch64-") || triple.starts_with("arm64-") {
        "aarch64"
    } else if triple.starts_with("x86_64-") || triple.starts_with("amd64-") {
        "x86_64"
    } else {
        return true;
    };

    let host_arch = match std::env::consts::ARCH {
        "aarch64" | "arm64" => "aarch64",
        "x86_64" => "x86_64",
        _ => return true,
    };
    if target_arch != host_arch {
        return true;
    }

    if triple.contains("apple-darwin") {
        !cfg!(target_os = "macos")
    } else if triple.contains("linux") {
        let target_env_matches = (triple.ends_with("-gnu") && cfg!(target_env = "gnu"))
            || (triple.ends_with("-musl") && cfg!(target_env = "musl"));
        !cfg!(target_os = "linux") || !target_env_matches
    } else if triple.contains("windows") {
        !cfg!(target_os = "windows")
            || (triple.contains("windows-msvc") != cfg!(target_env = "msvc"))
    } else {
        true
    }
}

fn zig_target_triple(rust_triple: &str) -> Option<&'static str> {
    match rust_triple {
        "x86_64-unknown-linux-gnu" => Some("x86_64-linux-gnu"),
        "aarch64-unknown-linux-gnu" => Some("aarch64-linux-gnu"),
        _ => None,
    }
}

fn workspace_root() -> Option<PathBuf> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for ancestor in manifest.ancestors() {
        if ancestor.join("Cargo.toml").exists() {
            // Check it's the workspace root (has [workspace])
            if let Ok(content) = std::fs::read_to_string(ancestor.join("Cargo.toml"))
                && content.contains("[workspace]")
            {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Linker, is_foreign_target, zig_target_triple};

    #[test]
    fn maps_supported_linux_targets_to_zig_triples() {
        assert_eq!(
            zig_target_triple("x86_64-unknown-linux-gnu"),
            Some("x86_64-linux-gnu")
        );
        assert_eq!(
            zig_target_triple("aarch64-unknown-linux-gnu"),
            Some("aarch64-linux-gnu")
        );
        assert_eq!(zig_target_triple("x86_64-pc-windows-gnu"), None);
    }

    #[test]
    fn recognizes_windows_abi_as_part_of_target_identity() {
        assert!(is_foreign_target("x86_64-pc-windows-gnu"));
        if cfg!(target_os = "windows") && cfg!(target_arch = "x86_64") {
            assert_eq!(
                is_foreign_target("x86_64-pc-windows-msvc"),
                !cfg!(target_env = "msvc")
            );
        }
    }

    #[test]
    fn wasm_uses_its_dedicated_linker_validation_path() {
        assert!(
            Linker::new_with_target("wasm32-unknown-unknown")
                .validate_cross_linker()
                .is_ok()
        );
    }

    #[test]
    fn native_unix_runtime_links_math_library_in_debug_and_release() {
        let linux = Linker::new_with_target("x86_64-unknown-linux-gnu");
        let wasm = Linker::new_with_target("wasm32-unknown-unknown");
        let windows = Linker::new_with_target("x86_64-pc-windows-msvc");

        assert!(linux.needs_unix_math_library());
        assert!(!wasm.needs_unix_math_library());
        assert!(!windows.needs_unix_math_library());
    }

    #[test]
    fn rejects_unverified_linux_abi_before_linking() {
        let linker = Linker::new_with_target("x86_64-unknown-linux-musl");
        let result = linker.validate_cross_linker();
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .contains("target x86_64-unknown-linux-musl is unsupported")
        );
    }
}
