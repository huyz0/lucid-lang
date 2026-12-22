//! Where the code that a model describes is read from: the disk, or a list of
//! files that a browser fetched. Lookups follow the same rules in both.
use super::project::ext;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};

pub trait Sources {
    /// The path without links or `..`. It must exist.
    fn canonical(&self, path: &Path) -> Result<PathBuf, String>;
    fn exists(&self, path: &Path) -> Result<bool, String>;
    fn is_dir(&self, path: &Path) -> bool;
    fn is_file(&self, path: &Path) -> bool;
    fn is_link(&self, path: &Path) -> bool;
    /// Source files and models anywhere in a folder. Build outputs,
    /// dependencies and links are left out.
    fn list(&self, dir: &Path) -> Result<Vec<PathBuf>, String>;
    fn read(&self, path: &Path) -> Result<String, String>;
    /// Says that all of these are about to be read. Fails if some are not here
    /// yet, after noting which.
    fn expect(&self, _: &[PathBuf]) -> Result<(), String> {
        Ok(())
    }
}

/// Folders that never hold the code that a model describes.
fn skipped(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | ".gradle"
            | ".idea"
            | "vendor"
            | "node_modules"
            | "target"
            | "build"
            | "dist"
            | "out"
    )
}

fn listed(path: &Path) -> bool {
    matches!(ext(path), "go" | "rs" | "kt" | "ts" | "java" | "qed")
}

pub struct Disk;

impl Sources for Disk {
    fn canonical(&self, path: &Path) -> Result<PathBuf, String> {
        path.canonicalize().map_err(|e| e.to_string())
    }
    fn exists(&self, path: &Path) -> Result<bool, String> {
        path.try_exists()
            .map_err(|e| format!("{}: {e}", path.display()))
    }
    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }
    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }
    fn is_link(&self, path: &Path) -> bool {
        path.is_symlink()
    }
    fn list(&self, dir: &Path) -> Result<Vec<PathBuf>, String> {
        let error = |e| format!("{}: {e}", dir.display());
        let mut out = vec![];
        for entry in std::fs::read_dir(dir).map_err(error)? {
            let entry = entry.map_err(error)?;
            let kind = entry.file_type().map_err(error)?;
            let path = entry.path();
            if kind.is_dir() {
                if !entry.file_name().to_str().is_some_and(skipped) {
                    out.extend(self.list(&path)?);
                }
            } else if kind.is_file() && listed(&path) {
                out.push(path)
            }
        }
        Ok(out)
    }
    fn read(&self, path: &Path) -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The files of a repository by path from its root. Their text can arrive
/// later: [`Listing::wanted`] names what a lookup needed and did not have.
#[derive(Default)]
pub struct Listing {
    files: BTreeMap<PathBuf, Option<Result<String, String>>>,
    dirs: BTreeSet<PathBuf>,
    links: BTreeSet<PathBuf>,
    wanted: RefCell<BTreeSet<PathBuf>>,
}

impl Listing {
    pub fn new(
        files: impl IntoIterator<Item = String>,
        links: impl IntoIterator<Item = String>,
    ) -> Self {
        let mut listing = Self {
            links: links.into_iter().map(PathBuf::from).collect(),
            ..Self::default()
        };
        listing.dirs.insert(PathBuf::new());
        for file in files {
            let path = PathBuf::from(file);
            let parents = path.ancestors().skip(1).map(Path::to_owned);
            listing.dirs.extend(parents);
            listing.files.insert(path, None);
        }
        listing
    }

    /// Gives the text of a listed file, or why it cannot be read.
    pub fn provide(&mut self, path: &str, text: Result<String, String>) {
        if let Some(slot) = self.files.get_mut(Path::new(path)) {
            *slot = Some(text);
        }
    }

    /// The files that lookups have missed since the last call.
    pub fn wanted(&self) -> Vec<PathBuf> {
        self.wanted.take().into_iter().collect()
    }

    /// Without `.` and `..`, or `None` above the root.
    fn normal(path: &Path) -> Option<PathBuf> {
        let mut out = PathBuf::new();
        for part in path.components() {
            match part {
                Component::CurDir => (),
                Component::Normal(name) => out.push(name),
                Component::ParentDir if out.pop() => (),
                _ => return None,
            }
        }
        Some(out)
    }
}

impl Sources for Listing {
    fn canonical(&self, path: &Path) -> Result<PathBuf, String> {
        Self::normal(path)
            .filter(|p| self.files.contains_key(p) || self.dirs.contains(p))
            .ok_or_else(|| format!("{}: no such file", path.display()))
    }
    fn exists(&self, path: &Path) -> Result<bool, String> {
        Ok(self.canonical(path).is_ok())
    }
    fn is_dir(&self, path: &Path) -> bool {
        Self::normal(path).is_some_and(|p| self.dirs.contains(&p))
    }
    fn is_file(&self, path: &Path) -> bool {
        Self::normal(path).is_some_and(|p| self.files.contains_key(&p))
    }
    fn is_link(&self, path: &Path) -> bool {
        Self::normal(path).is_some_and(|p| self.links.contains(&p))
    }
    fn list(&self, dir: &Path) -> Result<Vec<PathBuf>, String> {
        let dir = self.canonical(dir)?;
        let inside = |path: &&PathBuf| {
            let Ok(rest) = path.strip_prefix(&dir) else {
                return false;
            };
            let mut folders = rest.parent().into_iter().flat_map(Path::components);
            listed(path) && !folders.any(|f| f.as_os_str().to_str().is_some_and(skipped))
        };
        Ok(self.files.keys().filter(inside).cloned().collect())
    }
    fn read(&self, path: &Path) -> Result<String, String> {
        match Self::normal(path).and_then(|p| self.files.get(&p)) {
            Some(Some(text)) => text.clone(),
            Some(None) => {
                self.wanted.borrow_mut().insert(path.to_owned());
                Err(format!("{} is not loaded yet", path.display()))
            }
            None => Err(format!("{}: no such file", path.display())),
        }
    }
    fn expect(&self, paths: &[PathBuf]) -> Result<(), String> {
        let missing = |p: &&PathBuf| matches!(self.files.get(*p), Some(None));
        let mut wanted = self.wanted.borrow_mut();
        let before = wanted.len();
        wanted.extend(paths.iter().filter(missing).cloned());
        if wanted.len() > before {
            return Err("some files are not loaded yet".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing() -> Listing {
        let files = [
            "a/b/One.java",
            "a/Two.kt",
            "a/build/Three.kt",
            "a/note.txt",
            "a/m.qed",
            "ab/Four.go",
            "vendor/v/Five.rs",
        ];
        Listing::new(files.map(String::from), ["a/link".to_owned()])
    }

    fn list(at: &dyn Sources, dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = at
            .list(dir)
            .unwrap()
            .iter()
            .map(|p| p.strip_prefix(dir).unwrap().display().to_string())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_listing_knows_files_folders_and_links() {
        let at = listing();
        for (path, file, dir) in [
            ("a", false, true),
            ("a/b", false, true),
            ("", false, true),
            ("a/./b/../Two.kt", true, false),
            ("a/Two", false, false),
            ("../a", false, false),
            ("a/link", false, false),
        ] {
            let path = Path::new(path);
            assert_eq!(at.is_file(path), file, "{path:?}");
            assert_eq!(at.is_dir(path), dir, "{path:?}");
            assert_eq!(at.exists(path), Ok(file || dir), "{path:?}");
        }
        assert!(at.is_link(Path::new("a/./link")));
        assert!(!at.is_link(Path::new("a/b")));
        assert_eq!(at.canonical(Path::new("./a/b/..")).unwrap(), Path::new("a"));
        assert_eq!(
            at.canonical(Path::new("/a")).unwrap_err(),
            "/a: no such file"
        );
    }

    #[test]
    fn a_listing_and_the_disk_list_the_same_files() {
        let at = listing();
        let dir = std::env::temp_dir().join(format!("qedo-sources-{}", std::process::id()));
        for path in at.files.keys() {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
        }
        let all = ["a/Two.kt", "a/b/One.java", "a/m.qed", "ab/Four.go"];
        assert_eq!(list(&at, Path::new("")), all);
        assert_eq!(list(&Disk, &dir), all);
        // The folder that is asked for may itself have such a name.
        for sub in ["a", "a/build", "vendor"] {
            assert_eq!(list(&at, Path::new(sub)), list(&Disk, &dir.join(sub)));
        }
        assert_eq!(list(&at, Path::new("vendor")), ["v/Five.rs"]);
        assert!(at.list(Path::new("none")).is_err());
        assert!(Disk.list(&dir.join("none")).is_err());
        assert_eq!(Disk.expect(&[dir.join("none")]), Ok(()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_listing_says_which_texts_it_needs() {
        let mut at = listing();
        let [one, two] = ["a/b/One.java", "a/Two.kt"].map(PathBuf::from);
        assert_eq!(at.read(&one).unwrap_err(), "a/b/One.java is not loaded yet");
        assert_eq!(at.wanted(), std::slice::from_ref(&one));
        assert!(at.wanted().is_empty());
        at.provide("a/b/One.java", Ok("class One {}".into()));
        assert_eq!(at.read(&one).unwrap(), "class One {}");
        assert!(at.expect(&[one.clone(), two.clone()]).is_err());
        assert_eq!(at.wanted(), std::slice::from_ref(&two));
        at.provide("a/Two.kt", Err("too large".into()));
        assert_eq!(at.expect(&[one, two.clone()]), Ok(()));
        assert_eq!(at.read(&two).unwrap_err(), "too large");
        at.provide("gone.kt", Ok(String::new()));
        assert_eq!(
            at.read(Path::new("gone.kt")).unwrap_err(),
            "gone.kt: no such file"
        );
        assert!(at.wanted().is_empty());
    }
}
