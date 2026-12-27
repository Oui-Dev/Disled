// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The files of the plugins: the fingerprint of a plugin, which a change of
//! any of its files changes, and the import of a plugin from a zip file.
//! Neither follows a link, which could lead out of the folder, nor goes past
//! 5 000 files or 100 MiB.

use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sha2::{Digest, Sha256};
use tempfile::TempDir;
use zip::ZipArchive;
use zip::read::root_dir_common_filter;

use super::manifest::{self, Reason};

const MAX_FILES: usize = 5_000;
const MAX_BYTES: u64 = 100 * 1024 * 1024;
/// What the Finder and the Explorer write by themselves in a folder.
const IGNORED: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];

/// Bytes in lowercase hexadecimal, as the fingerprints and the catalog
/// write their digests.
pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The digests of the files read before, by path, size and date, so that
/// a scan reads only the files that changed.
#[derive(Debug, Default)]
pub struct Cache {
    files: HashMap<PathBuf, (u64, SystemTime, String)>,
}

impl Cache {
    fn digest(&mut self, path: &Path, metadata: &Metadata) -> io::Result<String> {
        let modified = metadata.modified()?;
        if let Some((size, date, digest)) = self.files.get(path)
            && *size == metadata.len()
            && *date == modified
        {
            return Ok(digest.clone());
        }
        let digest = hex(&Sha256::digest(fs::read(path)?));
        self.files
            .insert(path.to_owned(), (metadata.len(), modified, digest.clone()));
        Ok(digest)
    }

    /// Forgets a folder whose files were replaced: the new ones may have the
    /// size and the date of the former ones.
    pub fn forget(&mut self, folder: &Path) {
        self.files.retain(|path, _| !path.starts_with(folder));
    }
}

/// The files of a folder, by their path inside it with `/`.
struct Files {
    own: Vec<(String, PathBuf, Metadata)>,
    ignored: Vec<PathBuf>,
}

fn files(folder: &Path) -> Result<Files, Reason> {
    let mut own = Vec::new();
    let mut ignored = Vec::new();
    let mut pending = vec![(String::new(), folder.to_owned())];
    let mut bytes = 0;
    while let Some((prefix, dir)) = pending.pop() {
        let entries = fs::read_dir(&dir).map_err(|_| Reason::Io)?;
        for entry in entries {
            let entry = entry.map_err(|_| Reason::Io)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let ignores = IGNORED.contains(&name.as_str());
            let relative = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let metadata = fs::symlink_metadata(entry.path()).map_err(|_| Reason::Io)?;
            // A junction of Windows too.
            if metadata.is_symlink() {
                return Err(Reason::Link { path: relative });
            }
            if metadata.is_dir() {
                pending.push((relative, entry.path()));
                continue;
            }
            // After the folders: one of such a name holds files that count.
            if ignores {
                ignored.push(entry.path());
                continue;
            }
            bytes += metadata.len();
            own.push((relative, entry.path(), metadata));
            if own.len() > MAX_FILES || bytes > MAX_BYTES {
                return Err(Reason::Size);
            }
        }
    }
    own.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Files { own, ignored })
}

/// The fingerprint of a plugin: the SHA-256 of one line per file, sorted by
/// path, made of the path, a NUL, the size in decimal, a NUL, the SHA-256 of
/// the content in hexadecimal, and a newline.
pub fn fingerprint(folder: &Path, cache: &mut Cache) -> Result<String, Reason> {
    let mut list = Sha256::new();
    for (relative, path, metadata) in files(folder)?.own {
        let digest = cache.digest(&path, &metadata).map_err(|_| Reason::Io)?;
        list.update(format!("{relative}\0{}\0{digest}\n", metadata.len()));
    }
    Ok(hex(&list.finalize()))
}

/// A plugin that came out of its zip file, in a folder that no plugin can
/// take until `install`.
pub struct Unpacked {
    folder: TempDir,
    id: String,
}

impl Unpacked {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn fingerprint(&self) -> Result<String, Reason> {
        fingerprint(self.folder.path(), &mut Cache::default())
    }

    /// Puts the plugin in `plugins/<id>`, in place of the plugin of that id.
    /// The former one stays when the files cannot move.
    pub fn install(self) -> Result<String, Reason> {
        let unpacked = self.folder.path();
        let destination = unpacked.with_file_name(&self.id);
        let former = unpacked.with_extension("former");
        let replaces = destination.exists();
        if replaces {
            fs::rename(&destination, &former).map_err(|_| Reason::Io)?;
        }
        if fs::rename(unpacked, &destination).is_err() {
            if replaces {
                let _ = fs::rename(&former, &destination);
            }
            return Err(Reason::Io);
        }
        let _ = fs::remove_dir_all(&former);
        Ok(self.id)
    }
}

/// Unpacks the plugin of a zip file, whose `plugin.json` sits at its root or
/// in its only folder, and reads its manifest. The files that the fingerprint
/// ignores stay out, as the approval would not see them.
pub fn unpack(zip: impl Read + Seek, plugins: &Path) -> Result<Unpacked, Reason> {
    let mut archive = ZipArchive::new(zip).map_err(|_| Reason::Io)?;
    // An entry never gives more than it declares, or the extraction stops.
    let mut bytes = 0u64;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(|_| Reason::Io)?;
        if entry.is_symlink() {
            let path = entry.name().map(|name| name.into_owned());
            return Err(Reason::Link {
                path: path.unwrap_or_default(),
            });
        }
        bytes = bytes.saturating_add(entry.size());
    }
    if archive.len() > MAX_FILES || bytes > MAX_BYTES {
        return Err(Reason::Size);
    }
    let folder = tempfile::Builder::new()
        .prefix(".import-")
        .tempdir_in(plugins)
        .map_err(|_| Reason::Io)?;
    archive
        .extract_unwrapped_root_dir(folder.path(), root_dir_common_filter)
        .map_err(|_| Reason::Io)?;
    let _ = fs::remove_dir_all(folder.path().join("__MACOSX"));
    for path in files(folder.path())?.ignored {
        fs::remove_file(path).map_err(|_| Reason::Io)?;
    }
    let id = manifest::read_any(folder.path())?.id.to_string();
    Ok(Unpacked { folder, id })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::fs::File;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;

    const MANIFEST: &str = r#"{
        "api": 3, "id": "demo", "name": "Demo", "version": "1.0.0", "author": "test",
        "description": "A test plugin.",
        "run": { "default": ["demo"] }
    }"#;

    /// Writes a file, and its folders. Every file has the same date, as two
    /// that are written within one tick of the clock.
    pub(in crate::plugins) fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("folder");
        }
        let mut file = File::create(path).expect("file");
        file.write_all(text.as_bytes()).expect("write");
        file.set_modified(SystemTime::UNIX_EPOCH).expect("date");
    }

    #[test]
    fn the_fingerprint_follows_every_file_and_only_them() {
        let folder = tempfile::tempdir().expect("folder");
        let index = folder.path().join("lib/index.js");
        write(&index, "console.log(1)");
        let mut cache = Cache::default();
        let mut now = || fingerprint(folder.path(), &mut cache).expect("fingerprint");
        let first = now();
        write(&index, "console.log(2)");
        // The cache knows a file by its size and its date.
        let later = SystemTime::now() + std::time::Duration::from_secs(2);
        let file = File::options().write(true).open(&index).expect("file");
        file.set_modified(later).expect("date");
        let changed = now();
        assert_ne!(changed, first);
        write(&folder.path().join("lib/.DS_Store"), "x");
        assert_eq!(now(), changed);
        write(&folder.path().join("Thumbs.db/run.js"), "");
        assert_ne!(now(), changed);
    }

    /// The approvals keep this fingerprint: an app that computed it another
    /// way would ask for every approval again.
    #[test]
    fn the_fingerprint_of_the_approvals_does_not_change() {
        let folder = tempfile::tempdir().expect("folder");
        write(&folder.path().join("LICENSE"), "MIT\n");
        write(&folder.path().join("plugin.json"), "{\"api\":1}\n");
        write(
            &folder.path().join("lib/index.js"),
            "console.log(\"hello\");\n",
        );
        assert_eq!(
            fingerprint(folder.path(), &mut Cache::default()).as_deref(),
            Ok("87ba567ac6caa0efbc309eb0bc6db84b5d168f9be1c3462bd03cf8f2520d598a")
        );
    }

    /// A junction on Windows, where a link wants a privilege.
    #[test]
    fn a_link_is_refused() {
        let folder = tempfile::tempdir().expect("folder");
        let (plugin, outside) = (folder.path().join("demo"), folder.path().join("outside"));
        fs::create_dir(&plugin).expect("plugin");
        fs::create_dir(&outside).expect("outside");
        // A name that the fingerprint ignores hides no link.
        let link = plugin.join("Thumbs.db");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, &link).expect("link");
        #[cfg(windows)]
        std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([&link, &outside])
            .output()
            .expect("junction");
        assert_eq!(
            fingerprint(&plugin, &mut Cache::default()),
            Err(Reason::Link {
                path: "Thumbs.db".into()
            })
        );
    }

    /// A zip file of these files.
    pub(in crate::plugins) fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in files {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .expect("entry");
            writer.write_all(text.as_bytes()).expect("content");
        }
        writer.finish().expect("finish").into_inner()
    }

    /// Imports a zip file into `plugins/<id>`, as the host does.
    fn import(zip: Vec<u8>, plugins: &Path) -> Result<String, Reason> {
        unpack(Cursor::new(zip), plugins)?.install()
    }

    #[test]
    fn a_zip_imports_from_its_root_or_its_one_folder() {
        let folder = tempfile::tempdir().expect("folder");
        let demo = folder.path().join("demo");
        let root = zip(&[("plugin.json", MANIFEST), ("lib/index.js", "1")]);
        assert_eq!(import(root, folder.path()), Ok("demo".into()));
        assert!(demo.join("lib/index.js").is_file());

        let one_folder = zip(&[
            ("demo-1.0.0/plugin.json", MANIFEST),
            ("demo-1.0.0/index.js", "2"),
        ]);
        assert_eq!(import(one_folder, folder.path()), Ok("demo".into()));
        // The new version took the place of the old one.
        assert!(demo.join("index.js").is_file());
        assert!(!demo.join("lib").exists());
        // Nothing of the imports stays behind.
        assert_eq!(fs::read_dir(folder.path()).expect("plugins").count(), 1);
    }

    /// Node runs `desktop.ini` as it runs `index.js`.
    #[test]
    fn a_zip_brings_no_file_that_the_fingerprint_ignores() {
        let folder = tempfile::tempdir().expect("folder");
        let files = zip(&[("plugin.json", MANIFEST), ("lib/desktop.ini", "run()")]);
        assert_eq!(import(files, folder.path()), Ok("demo".into()));
        assert!(!folder.path().join("demo/lib/desktop.ini").exists());
    }

    fn bomb(bytes: u64) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new_stream(Vec::new());
        writer
            .start_file("big", SimpleFileOptions::default())
            .expect("entry");
        io::copy(&mut io::repeat(0).take(bytes), &mut writer).expect("content");
        writer.finish().expect("finish").into_inner()
    }

    #[test]
    fn a_refused_zip_leaves_nothing() {
        let mut link = zip::ZipWriter::new(Cursor::new(Vec::new()));
        link.add_symlink("link", "/etc/passwd", SimpleFileOptions::default())
            .expect("link");
        let link = link.finish().expect("finish").into_inner();
        // A central directory that lies about the size of its entry.
        let says = |bytes: u32| {
            let mut lie = bomb(5_000_000);
            let size = lie
                .windows(4)
                .rposition(|at| at == 5_000_000u32.to_le_bytes())
                .expect("size");
            lie[size..size + 4].copy_from_slice(&bytes.to_le_bytes());
            lie
        };

        for (name, zip, reason) in [
            (
                "a path out of the folder",
                zip(&[("plugin.json", MANIFEST), ("../x", "pwned")]),
                Reason::Io,
            ),
            (
                "a link",
                link,
                Reason::Link {
                    path: "link".into(),
                },
            ),
            ("too large", says(MAX_BYTES as u32 + 1), Reason::Size),
            ("larger than it says", says(100), Reason::Io),
            (
                "two folders",
                zip(&[("a/plugin.json", MANIFEST), ("b/plugin.json", MANIFEST)]),
                Reason::Missing,
            ),
        ] {
            let plugins = tempfile::tempdir().expect("plugins");
            assert_eq!(import(zip, plugins.path()), Err(reason), "{name}");
            let left = fs::read_dir(plugins.path()).expect("plugins").count();
            assert_eq!(left, 0, "{name}");
        }
    }

    #[test]
    fn an_install_that_fails_leaves_the_former_plugin() {
        let folder = tempfile::tempdir().expect("folder");
        let former = folder.path().join("demo/former.js");
        write(&former, "1");
        let files = Cursor::new(zip(&[("plugin.json", MANIFEST)]));
        let unpacked = unpack(files, folder.path()).expect("unpacked");
        fs::remove_dir_all(unpacked.folder.path()).expect("removed");
        assert_eq!(unpacked.install(), Err(Reason::Io));
        assert!(former.is_file());
    }
}
