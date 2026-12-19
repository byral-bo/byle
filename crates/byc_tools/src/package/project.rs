use std::path::{Path, PathBuf};

/// Find the project root by walking up from `start` looking for by.toml.
pub fn find_project_root(start: &Path) -> Option<PathBuf> {
    let mut current = Some(start.to_path_buf());
    while let Some(dir) = current {
        if dir.join("by.toml").exists() {
            return Some(dir);
        }
        current = dir.parent().map(|p| p.to_path_buf());
    }
    None
}

/// Locate the main source file for a project.
pub fn main_source_path(project_root: &Path) -> Option<PathBuf> {
    if let Ok(manifest) = super::Manifest::find_in_directory(project_root) {
        let configured_main = manifest.project_main();
        if !configured_main.is_empty() {
            return Some(project_root.join(configured_main));
        }
    }

    // Without an explicit manifest entry, preserve the conventional priority.
    let app_byx = project_root.join("app.byx");
    if app_byx.exists() {
        return Some(app_byx);
    }
    let byx_path = project_root.join("src").join("main.byx");
    if byx_path.exists() {
        return Some(byx_path);
    }
    let by_path = project_root.join("src").join("main.by");
    if by_path.exists() {
        Some(by_path)
    } else {
        None
    }
}

/// Locate test files in a project.
pub fn test_source_paths(project_root: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let tests_dir = project_root.join("tests");
    if tests_dir.is_dir()
        && let Ok(entries) = std::fs::read_dir(&tests_dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|extension| extension == "by") {
                paths.push(path);
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(0);

    struct TestProject(PathBuf);

    impl TestProject {
        fn new() -> Self {
            let id = NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "byle-project-resolution-{}-{id}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn write(&self, relative: &str, content: &str) {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
    }

    impl Drop for TestProject {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn manifest_main_overrides_conventional_entry_points() {
        let project = TestProject::new();
        project.write(
            "by.toml",
            "[project]\nname = \"app\"\nmain = \"src/worker.by\"\n",
        );
        project.write("app.byx", "app ui\n");
        project.write("src/main.by", "fn main():\n    return\n");
        project.write("src/worker.by", "fn main():\n    return\n");

        assert_eq!(
            main_source_path(&project.0),
            Some(project.0.join("src/worker.by"))
        );
    }

    #[test]
    fn manifest_main_may_be_declared_as_a_legacy_flat_field() {
        let project = TestProject::new();
        project.write("by.toml", "name = \"app\"\nmain = \"cmd/main.by\"\n");

        assert_eq!(
            main_source_path(&project.0),
            Some(project.0.join("cmd/main.by"))
        );
    }

    #[test]
    fn missing_configured_entry_is_not_silently_replaced_by_a_convention() {
        let project = TestProject::new();
        project.write(
            "by.toml",
            "[project]\nname = \"app\"\nmain = \"src/missing.by\"\n",
        );
        project.write("src/main.by", "fn main():\n    return\n");

        assert_eq!(
            main_source_path(&project.0),
            Some(project.0.join("src/missing.by"))
        );
    }

    #[test]
    fn conventional_entry_point_prefers_root_ui_then_src_ui_then_native() {
        let project = TestProject::new();
        project.write("by.toml", "name = \"app\"\n");
        project.write("src/main.by", "fn main():\n    return\n");
        project.write("src/main.byx", "app ui\n");
        assert_eq!(
            main_source_path(&project.0),
            Some(project.0.join("src/main.byx"))
        );

        project.write("app.byx", "app ui\n");
        assert_eq!(
            main_source_path(&project.0),
            Some(project.0.join("app.byx"))
        );
    }
}
