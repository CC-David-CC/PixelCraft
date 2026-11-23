// SPDX-License-Identifier: MIT
//! PixelCraft in the browser, for Playground (patches/aseprite.yaml in github.com/daijro/openplayground).
//!
//! wasm32-unknown-unknown has no clock, no files and no process: `Instant::now` and `SystemTime::now` panic there,
//! every file call fails, and `env::temp_dir` and `process::id` panic. The modules that use them take `std` from here
//! instead, through one `#[cfg(target_arch = "wasm32")] use crate::playground::std;` line at each one's end (a local `std`
//! shadows the standard library's name in that module; everything else in it still comes from the real std):
//!   time     web-time's Instant and SystemTime;
//!   env      `temp_dir` is /tmp;
//!   process  `id` is 1;
//!   fs       an in-memory file system, each change noted for the page to mirror to Playground's Files.
//! And `image`, whose `open` reads those in-memory files, and [`save`] for `RgbaImage::save`.
//! Native builds don't compile this file.

pub mod std {
    pub use ::std::*;

    pub mod time {
        pub use web_time::*;
    }

    pub mod env {
        pub use ::std::env::*;

        pub fn temp_dir() -> ::std::path::PathBuf {
            "/tmp".into()
        }
    }

    pub mod process {
        pub use ::std::process::*;

        pub fn id() -> u32 {
            1
        }
    }

    pub mod fs {
        // What isn't here (OpenOptions, metadata, ...) is std's, which fails on a page.
        pub use ::std::fs::*;
        use ::std::cell::RefCell;
        use ::std::collections::{BTreeMap, BTreeSet};
        use ::std::ffi::OsString;
        use ::std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
        use ::std::path::{Component, Path, PathBuf};

        enum Entry {
            Dir,
            File(Vec<u8>),
        }

        #[derive(Default)]
        struct Tree {
            entries: BTreeMap<PathBuf, Entry>,
            /// Paths written or removed since the last [`changes`].
            changed: BTreeSet<PathBuf>,
        }

        thread_local! {
            static TREE: RefCell<Tree> = RefCell::default();
        }

        fn with<T>(f: impl FnOnce(&mut Tree) -> T) -> T {
            TREE.with(|t| f(&mut t.borrow_mut()))
        }

        /// `/a/./b/../c` -> `/a/c`: one spelling per file (relative paths start at `/`).
        fn key(p: &Path) -> PathBuf {
            let mut out = PathBuf::from("/");
            for c in p.components() {
                match c {
                    Component::ParentDir => {
                        out.pop();
                    }
                    Component::Normal(n) => out.push(n),
                    _ => {}
                }
            }
            out
        }

        fn missing(p: &Path) -> io::Error {
            io::Error::new(io::ErrorKind::NotFound, format!("{} does not exist", p.display()))
        }

        impl Tree {
            fn put(&mut self, p: PathBuf, bytes: Vec<u8>) {
                for dir in p.ancestors().skip(1) {
                    self.entries.entry(dir.to_path_buf()).or_insert(Entry::Dir);
                }
                self.entries.insert(p, Entry::File(bytes));
            }
            /// `p` and everything below it.
            fn below(&self, p: &Path) -> Vec<PathBuf> {
                self.entries.range(p.to_path_buf()..).map(|(k, _)| k).take_while(|k| k.starts_with(p)).cloned().collect()
            }
        }

        /// Stores a file without noting a change (a file the page brings in from Files or a drop).
        pub fn put(p: &Path, bytes: Vec<u8>) {
            with(|t| t.put(key(p), bytes));
        }

        /// The paths changed since the last call: each now holds what Files should hold, or is gone.
        pub fn changes() -> Vec<PathBuf> {
            with(|t| ::std::mem::take(&mut t.changed).into_iter().collect())
        }

        pub fn exists(p: &Path) -> bool {
            TREE.with(|t| t.borrow().entries.contains_key(&key(p)))
        }

        pub fn is_file(p: &Path) -> bool {
            TREE.with(|t| matches!(t.borrow().entries.get(&key(p)), Some(Entry::File(_))))
        }

        pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(p: P, bytes: C) -> io::Result<()> {
            let p = key(p.as_ref());
            with(|t| {
                t.put(p.clone(), bytes.as_ref().to_vec());
                t.changed.insert(p);
            });
            Ok(())
        }

        pub fn read<P: AsRef<Path>>(p: P) -> io::Result<Vec<u8>> {
            TREE.with(|t| match t.borrow().entries.get(&key(p.as_ref())) {
                Some(Entry::File(bytes)) => Ok(bytes.clone()),
                _ => Err(missing(p.as_ref())),
            })
        }

        pub fn read_to_string<P: AsRef<Path>>(p: P) -> io::Result<String> {
            String::from_utf8(read(p)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        }

        pub fn create_dir_all<P: AsRef<Path>>(p: P) -> io::Result<()> {
            let p = key(p.as_ref());
            with(|t| {
                for dir in p.ancestors() {
                    t.entries.entry(dir.to_path_buf()).or_insert(Entry::Dir);
                }
            });
            Ok(())
        }

        pub fn create_dir<P: AsRef<Path>>(p: P) -> io::Result<()> {
            create_dir_all(p)
        }

        pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
            let bytes = read(from)?;
            let len = bytes.len() as u64;
            write(to, bytes).map(|()| len)
        }

        pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
            let bytes = read(&from)?;
            remove_file(&from)?;
            // The temporary file never was a change: only its new name is.
            with(|t| t.changed.remove(&key(from.as_ref())));
            write(to, bytes)
        }

        pub fn remove_file<P: AsRef<Path>>(p: P) -> io::Result<()> {
            let p = key(p.as_ref());
            with(|t| {
                match t.entries.get(&p) {
                    Some(Entry::File(_)) => {}
                    Some(Entry::Dir) => return Err(io::ErrorKind::IsADirectory.into()),
                    None => return Err(missing(&p)),
                }
                t.entries.remove(&p);
                t.changed.insert(p);
                Ok(())
            })
        }

        pub fn remove_dir(p: &Path) -> io::Result<()> {
            let p = key(p);
            with(|t| {
                if !matches!(t.entries.get(&p), Some(Entry::Dir)) {
                    return Err(io::ErrorKind::NotADirectory.into());
                }
                if t.below(&p).len() > 1 {
                    return Err(io::ErrorKind::DirectoryNotEmpty.into());
                }
                t.entries.remove(&p);
                Ok(())
            })
        }

        // The virtual filesystem has no links. Exclusive publication can use a copy.
        pub fn hard_link(_from: &Path, _to: &Path) -> io::Result<()> {
            Err(io::ErrorKind::Unsupported.into())
        }

        pub fn remove_dir_all<P: AsRef<Path>>(p: P) -> io::Result<()> {
            let p = key(p.as_ref());
            with(|t| {
                for gone in t.below(&p) {
                    t.entries.remove(&gone);
                    t.changed.insert(gone);
                }
            });
            Ok(())
        }

        pub struct DirEntry(PathBuf);
        pub struct FileType(bool);
        pub struct Metadata {
            len: u64,
            file: bool,
        }

        pub fn symlink_metadata(p: &Path) -> io::Result<Metadata> {
            TREE.with(|t| match t.borrow().entries.get(&key(p)) {
                Some(Entry::Dir) => Ok(Metadata { len: 0, file: false }),
                Some(Entry::File(bytes)) => Ok(Metadata { len: bytes.len() as u64, file: true }),
                None => Err(missing(p)),
            })
        }

        impl DirEntry {
            pub fn path(&self) -> PathBuf {
                self.0.clone()
            }
            pub fn file_name(&self) -> OsString {
                self.0.file_name().unwrap_or_default().to_owned()
            }
            pub fn file_type(&self) -> io::Result<FileType> {
                Ok(FileType(is_file(&self.0)))
            }
            pub fn metadata(&self) -> io::Result<Metadata> {
                symlink_metadata(&self.0)
            }
        }

        impl FileType {
            pub fn is_file(&self) -> bool {
                self.0
            }
            pub fn is_dir(&self) -> bool {
                !self.0
            }
            pub fn is_symlink(&self) -> bool {
                false
            }
        }

        impl Metadata {
            pub fn len(&self) -> u64 {
                self.len
            }

            pub fn file_type(&self) -> FileType {
                FileType(self.file)
            }

            pub fn is_file(&self) -> bool {
                self.file
            }

            pub fn is_dir(&self) -> bool {
                !self.file
            }
        }

        pub fn read_dir<P: AsRef<Path>>(p: P) -> io::Result<::std::vec::IntoIter<io::Result<DirEntry>>> {
            let dir = key(p.as_ref());
            if TREE.with(|t| !matches!(t.borrow().entries.get(&dir), Some(Entry::Dir))) {
                return Err(missing(&dir));
            }
            let entries = TREE.with(|t| {
                t.borrow().below(&dir).into_iter().filter(|k| k.parent() == Some(&dir)).map(|k| Ok(DirEntry(k))).collect::<Vec<_>>()
            });
            Ok(entries.into_iter())
        }

        /// A file's bytes, read whole when it opens; one made by `create` is stored back when flushed or dropped.
        pub struct File {
            data: Cursor<Vec<u8>>,
            /// Where written bytes go, for a file made by `create`.
            to: Option<PathBuf>,
            dirty: bool,
        }

        impl File {
            pub fn open<P: AsRef<Path>>(p: P) -> io::Result<File> {
                Ok(File { data: Cursor::new(read(p)?), to: None, dirty: false })
            }
            pub fn create<P: AsRef<Path>>(p: P) -> io::Result<File> {
                write(p.as_ref(), [])?;
                Ok(File { data: Cursor::new(Vec::new()), to: Some(key(p.as_ref())), dirty: false })
            }
            pub fn create_new(p: &Path) -> io::Result<File> {
                if exists(p) {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
                Self::create(p)
            }
            pub fn metadata(&self) -> io::Result<Metadata> {
                Ok(Metadata { len: self.data.get_ref().len() as u64, file: true })
            }
            fn store(&mut self) {
                if let (true, Some(to)) = (self.dirty, &self.to) {
                    let _ = write(to, self.data.get_ref());
                    self.dirty = false;
                }
            }
        }

        impl Read for File {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.data.read(buf)
            }
        }

        impl Seek for File {
            fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
                self.data.seek(pos)
            }
        }

        impl Write for File {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if self.to.is_none() {
                    return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is open to read"));
                }
                self.dirty = true;
                self.data.write(buf)
            }
            fn flush(&mut self) -> io::Result<()> {
                self.store();
                Ok(())
            }
        }

        impl Drop for File {
            fn drop(&mut self) {
                self.store();
            }
        }
    }
}

/// The `image` crate, whose `open` reads the in-memory files (the real one reads the disk).
pub mod image {
    pub use ::image::*;

    pub fn open<P: AsRef<::std::path::Path>>(path: P) -> ImageResult<DynamicImage> {
        load_from_memory(&super::std::fs::read(path)?)
    }
}

/// `RgbaImage::save(path)` as a PNG in the in-memory files (the real one writes the disk).
pub fn save(im: &::image::RgbaImage, path: impl AsRef<::std::path::Path>) -> ::image::ImageResult<()> {
    let mut png = ::std::io::Cursor::new(Vec::new());
    im.write_to(&mut png, ::image::ImageFormat::Png)?;
    Ok(std::fs::write(path, png.into_inner())?)
}
