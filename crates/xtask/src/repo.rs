//! The files of the repository.

use std::{collections::BTreeSet, io, path::Path, process::Command};

/// A text file of the repository.
pub struct File {
    /// The path from the repository root, with `/` between its parts.
    pub path: String,
    /// The contents.
    pub text: String,
}

/// The repository's text files: every UTF-8 file that git tracks, or would track once added; and
/// the paths of all of those files, the others among them.
pub struct Repo {
    files: Vec<File>,
    paths: Vec<String>,
}

impl Repo {
    /// The files of the repository that holds this crate.
    pub fn load() -> io::Result<Self> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let listing = Command::new("git")
            .args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ])
            .current_dir(&root)
            .output()?;
        if !listing.status.success() {
            return Err(io::Error::other("git ls-files failed"));
        }
        Self::from_listing(&listing.stdout, |path| read(&root.join(path)))
    }

    /// The text files among `listing`, git's list of paths separated by NUL bytes, each read
    /// with `read`.
    fn from_listing(
        listing: &[u8],
        read: impl Fn(&str) -> io::Result<Vec<u8>>,
    ) -> io::Result<Self> {
        let mut files = Vec::new();
        let mut paths = Vec::new();
        let listing = String::from_utf8_lossy(listing);
        for path in listing.split('\0').filter(|path| !path.is_empty()) {
            let bytes = match read(path) {
                Ok(bytes) => bytes,
                // git still lists a file deleted from the working tree until the deletion is
                // staged.
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(io::Error::new(error.kind(), format!("{path}: {error}"))),
            };
            paths.push(path.to_owned());
            if let Ok(text) = String::from_utf8(bytes) {
                files.push(File {
                    path: path.to_owned(),
                    text,
                });
            }
        }
        Ok(Self { files, paths })
    }

    /// The repository without the text of the files at `paths`, whose paths it keeps.
    pub fn without(&self, paths: &BTreeSet<String>) -> Self {
        Self {
            files: self
                .files
                .iter()
                .filter(|file| !paths.contains(&file.path))
                .map(|file| File {
                    path: file.path.clone(),
                    text: file.text.clone(),
                })
                .collect(),
            paths: self.paths.clone(),
        }
    }

    /// The path of every file, text or not.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.paths.iter().map(String::as_str)
    }

    /// Every file.
    pub fn files(&self) -> impl Iterator<Item = &File> {
        self.files.iter()
    }

    /// The file at `path`.
    pub fn file(&self, path: &str) -> Option<&File> {
        self.files.iter().find(|file| file.path == path)
    }

    /// Whether `path` is a file of the repository, text or not, or a directory that holds one.
    pub fn has(&self, path: &str) -> bool {
        let directory = format!("{}/", path.trim_end_matches('/'));
        path.is_empty()
            || self
                .paths
                .iter()
                .any(|held| held == path || held.starts_with(&directory))
    }
}

#[cfg(test)]
impl Repo {
    /// A repository of `(path, text)` pairs.
    pub fn of(files: &[(&str, &str)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, text)| File {
                    path: (*path).to_owned(),
                    text: (*text).to_owned(),
                })
                .collect(),
            paths: files.iter().map(|(path, _)| (*path).to_owned()).collect(),
        }
    }
}

/// The bytes of the file at `path`.
#[expect(
    clippy::disallowed_methods,
    reason = "the checks run as a synchronous program, with no async runtime to stall"
)]
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    std::fs::read(path)
}

/// Writes `text` to the file at `path`, a path from the repository root, with line feeds,
/// creating the directories above it that don't exist yet.
#[expect(
    clippy::disallowed_methods,
    reason = "the checks run as a synchronous program, with no async runtime to stall"
)]
pub fn write(path: &str, text: &str) -> io::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)
}

/// Deletes the file at `path`, a path from the repository root, and each directory above it that
/// it leaves empty.
#[expect(
    clippy::disallowed_methods,
    reason = "the checks run as a synchronous program, with no async runtime to stall"
)]
pub fn delete(path: &str) -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::remove_file(root.join(path))?;
    let mut directory = Path::new(path).parent();
    while let Some(parent) = directory.filter(|parent| !parent.as_os_str().is_empty()) {
        if std::fs::remove_dir(root.join(parent)).is_err() {
            break;
        }
        directory = parent.parent();
    }
    Ok(())
}

/// Makes the directory at `path`, a path from the repository root, empty: it removes what the
/// directory holds, or creates it.
#[expect(
    clippy::disallowed_methods,
    reason = "the checks run as a synchronous program, with no async runtime to stall"
)]
pub fn empty_directory(path: &str) -> io::Result<()> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    match std::fs::remove_dir_all(&directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    std::fs::create_dir_all(directory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_12_a_listed_file_that_cant_be_read_fails_the_checks() {
        let read = |path: &str| match path {
            "gone.md" => Err(io::Error::from(io::ErrorKind::NotFound)),
            "locked.md" => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            _ => Ok(b"# Text\n".to_vec()),
        };

        let deleted = Repo::from_listing(b"a.md\0gone.md\0", read).unwrap();
        let unreadable = Repo::from_listing(b"a.md\0locked.md\0", read).err();

        let paths: Vec<&str> = deleted.files().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["a.md"]);
        assert!(
            unreadable.is_some_and(|error| error.to_string().contains("locked.md")),
            "a file that exists but can't be read must fail the checks"
        );
    }

    #[test]
    fn doc_12_a_file_that_isn_t_text_is_one_of_the_repository_s() {
        let read = |path: &str| match path {
            "docs/logo.png" => Ok(vec![0x89, b'P', b'N', b'G', 0xff]),
            _ => Ok(b"# Text\n".to_vec()),
        };

        let repo = Repo::from_listing(b"docs/a.md\0docs/logo.png\0", read).unwrap();

        assert!(repo.file("docs/logo.png").is_none());
        assert!(repo.has("docs/logo.png"));
    }
}
