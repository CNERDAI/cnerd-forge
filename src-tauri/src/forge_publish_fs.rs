#![cfg(target_os = "macos")]

use std::{
    ffi::{CStr, CString, OsStr},
    fs::File,
    io::{self, ErrorKind, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::ffi::OsStrExt,
    },
    path::{Component, Path},
};

// Resolve descendants relative to an open directory. A symlink replacing a
// previously checked directory can't redirect stage creation, swap or cleanup.
pub(super) struct Directory(File);

fn name(value: &OsStr) -> io::Result<CString> {
    CString::new(value.as_bytes())
        .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "Invalid file name"))
}

fn result(code: libc::c_int) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn file_at(parent: &File, component: &CStr, flags: libc::c_int, mode: u32) -> io::Result<File> {
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            component.as_ptr(),
            flags | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            mode as libc::c_uint,
        )
    };
    if fd < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}

impl Directory {
    pub(super) fn open(path: &Path) -> io::Result<Self> {
        if !path.is_absolute() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "Expected an absolute directory",
            ));
        }
        Self(File::open("/")?).descend(path.strip_prefix("/").map_err(io::Error::other)?, false)
    }

    pub(super) fn descend(&self, relative: &Path, create: bool) -> io::Result<Self> {
        let mut directory = Self(self.0.try_clone()?);
        for component in relative.components() {
            let Component::Normal(component) = component else {
                return Err(io::Error::new(
                    ErrorKind::InvalidInput,
                    "Invalid relative directory",
                ));
            };
            directory = directory.child(component, create)?;
        }
        Ok(directory)
    }

    fn child(&self, child: &OsStr, create: bool) -> io::Result<Self> {
        let child = name(child)?;
        let open = || file_at(&self.0, &child, libc::O_RDONLY | libc::O_DIRECTORY, 0).map(Self);
        match open() {
            Err(error) if create && error.kind() == ErrorKind::NotFound => {
                match result(unsafe { libc::mkdirat(self.0.as_raw_fd(), child.as_ptr(), 0o700) }) {
                    Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error),
                    _ => {}
                }
                self.sync()?;
                open()
            }
            outcome => outcome,
        }
    }

    pub(super) fn make_dir(&self, child: &OsStr) -> io::Result<Self> {
        let child = name(child)?;
        result(unsafe { libc::mkdirat(self.0.as_raw_fd(), child.as_ptr(), 0o700) })?;
        file_at(&self.0, &child, libc::O_RDONLY | libc::O_DIRECTORY, 0).map(Self)
    }

    pub(super) fn write(&self, leaf: &OsStr, bytes: &[u8], mode: u32) -> io::Result<()> {
        let mut file = file_at(
            &self.0,
            &name(leaf)?,
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
            mode,
        )?;
        result(unsafe { libc::fchmod(file.as_raw_fd(), mode as libc::mode_t) })?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    pub(super) fn rename(&self, from: &OsStr, to: &OsStr, swap: bool) -> io::Result<()> {
        let from = name(from)?;
        let to = name(to)?;
        let flags = if swap {
            libc::RENAME_SWAP
        } else {
            libc::RENAME_EXCL
        };
        let fd = self.0.as_raw_fd();
        result(unsafe { libc::renameatx_np(fd, from.as_ptr(), fd, to.as_ptr(), flags) })
    }

    pub(super) fn matches_path(&self, path: &Path) -> io::Result<bool> {
        use std::os::unix::fs::MetadataExt;
        let expected = self.0.metadata()?;
        let actual = Self::open(path)?.0.metadata()?;
        Ok(expected.dev() == actual.dev() && expected.ino() == actual.ino())
    }

    pub(super) fn discard(&self, leaf: &OsStr, directory: bool) -> io::Result<()> {
        let leaf = name(leaf)?;
        if directory {
            let child = Self(file_at(
                &self.0,
                &leaf,
                libc::O_RDONLY | libc::O_DIRECTORY,
                0,
            )?);
            child.discard_contents()?;
        }
        result(unsafe {
            libc::unlinkat(
                self.0.as_raw_fd(),
                leaf.as_ptr(),
                if directory { libc::AT_REMOVEDIR } else { 0 },
            )
        })
    }

    fn discard_contents(&self) -> io::Result<()> {
        let fd = unsafe { libc::dup(self.0.as_raw_fd()) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let stream = unsafe { libc::fdopendir(fd) };
        if stream.is_null() {
            let error = io::Error::last_os_error();
            unsafe {
                libc::close(fd);
            }
            return Err(error);
        }
        let outcome = (|| {
            loop {
                let dirent = unsafe { libc::readdir(stream) };
                if dirent.is_null() {
                    break;
                }
                let path = unsafe { CStr::from_ptr((*dirent).d_name.as_ptr()) }.to_bytes();
                if matches!(path, b"." | b"..") {
                    continue;
                }
                let child = OsStr::from_bytes(path);
                // If the type changed after listing, unlinkat treats links
                // as links, and recursion opens directories with O_NOFOLLOW.
                let is_dir = unsafe { (*dirent).d_type == libc::DT_DIR };
                self.discard(child, is_dir)?;
            }
            Ok(())
        })();
        unsafe {
            libc::closedir(stream);
        }
        outcome
    }

    pub(super) fn sync(&self) -> io::Result<()> {
        self.0.sync_all()
    }
}
