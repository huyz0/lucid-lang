//! Keeping states and steps on disk (Unix only).
//!
//! A full segment of encoded states is appended to a file and mapped back
//! into memory read-only, so its bytes are read exactly as before but the
//! operating system keeps in memory only the pages in use: the frontier
//! being expanded and the recently added states that successors are
//! compared with. The lists with an entry per state or step have files of
//! their own (see [`crate::column`]). What grows in memory is mostly the hash table.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

/// Offsets of mapped segments are multiples of this (a multiple of every
/// common page size).
const ALIGN: u64 = 1 << 16;

mod sys {
    use std::ffi::c_void;
    pub const PROT_READ: i32 = 1;
    pub const MAP_SHARED: i32 = 1;
    pub const MADV_DONTNEED: i32 = 4;
    extern "C" {
        pub fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: i32,
            flags: i32,
            fd: i32,
            offset: i64,
        ) -> *mut c_void;
        pub fn munmap(addr: *mut c_void, len: usize) -> i32;
        pub fn madvise(addr: *mut c_void, len: usize, advice: i32) -> i32;
    }
}

/// A read-only mapping of part of a file.
pub struct Mapped {
    ptr: *const u8,
    len: usize,
}

// SAFETY: the mapping is read-only and owned by this value; it is unmapped
// only on drop, when no borrow of its bytes is left.
unsafe impl Send for Mapped {}
unsafe impl Sync for Mapped {}

impl Mapped {
    /// A mapping of nothing.
    pub fn empty() -> Mapped {
        Mapped {
            // Aligned for every type that a column can hold.
            ptr: std::ptr::NonNull::<u64>::dangling().as_ptr().cast(),
            len: 0,
        }
    }

    /// Maps `len` bytes of `file` from `offset` (a multiple of `ALIGN`).
    pub fn new(file: &File, offset: u64, len: usize) -> std::io::Result<Mapped> {
        use std::os::fd::AsRawFd;
        if len == 0 {
            return Ok(Mapped::empty());
        }
        // SAFETY: a fresh shared read-only mapping of a file we keep open;
        // the kernel checks the arguments.
        let p = unsafe {
            sys::mmap(
                std::ptr::null_mut(),
                len,
                sys::PROT_READ,
                sys::MAP_SHARED,
                file.as_raw_fd(),
                offset as i64,
            )
        };
        if p as isize == -1 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Mapped {
            ptr: p as *const u8,
            len,
        })
    }

    pub fn bytes(&self) -> &[u8] {
        // SAFETY: `ptr` maps `len` readable bytes for as long as `self`
        // lives (or is dangling with `len` 0). The file region is never
        // written again while mapped.
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Mapped {
    /// Gives back the memory of the pages read so far. They are read again
    /// from the file (or the system's cache of it) when they are needed.
    pub fn release(&self) {
        if self.len > 0 {
            // SAFETY: the region is a shared read-only mapping of a file, so
            // dropping its pages does not change what it holds. Failing only
            // keeps the memory in use.
            unsafe {
                sys::madvise(self.ptr as *mut _, self.len, sys::MADV_DONTNEED);
            }
        }
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        if self.len > 0 {
            // SAFETY: unmaps exactly the region mapped in `new`.
            unsafe {
                sys::munmap(self.ptr as *mut _, self.len);
            }
        }
    }
}

/// Opens (or creates) `path` to read and write, keeping its first `keep`
/// bytes.
pub fn open(path: &Path, keep: u64) -> std::io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.set_len(keep)?;
    Ok(file)
}

/// A claim on the files in a directory, for as long as it lives (see
/// [`claim`]).
pub struct Claim(File);

impl Drop for Claim {
    /// Closing the file is not enough: a process that another thread is just
    /// starting holds a copy of it for a moment, and the lock with it.
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Claims the files in `dir`, so that no other run overwrites files that are
/// mapped. Where files cannot be locked, it claims nothing.
pub fn claim(dir: &Path) -> std::io::Result<Claim> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("lock"))?;
    match file.try_lock() {
        Err(std::fs::TryLockError::WouldBlock) => {
            let why = "another run is using this directory";
            Err(std::io::Error::new(std::io::ErrorKind::ResourceBusy, why))
        }
        _ => Ok(Claim(file)),
    }
}

/// Removes the checkpoint in `dir`, unless a run is using it. A checkpoint
/// that cannot be removed is reported by the run that starts there.
pub fn forget(dir: &Path) {
    if let Ok(_claim) = claim(dir) {
        let _ = std::fs::remove_file(dir.join(crate::checkpoint::FILE));
    }
}

/// The file full segments are moved to.
pub struct Spill {
    file: File,
    /// Where the next segment goes (a multiple of `ALIGN`).
    end: u64,
    /// Writing failed, so no more segments go here.
    pub broken: bool,
}

impl Spill {
    /// Opens (or creates) `path`, keeping its first `keep` bytes: segments
    /// written before, for a resumed run (0 for a new one).
    pub fn open(path: &Path, keep: u64) -> std::io::Result<Spill> {
        Ok(Spill {
            file: open(path, keep)?,
            end: keep.next_multiple_of(ALIGN),
            broken: false,
        })
    }

    /// A spill file where every write fails (the disk is full).
    #[cfg(all(test, target_os = "linux"))]
    pub fn full() -> Spill {
        let file = OpenOptions::new().write(true).open("/dev/full").unwrap();
        Spill {
            file,
            end: 0,
            broken: false,
        }
    }

    /// Appends a segment; returns where it went and its mapping.
    pub fn put(&mut self, bytes: &[u8]) -> std::io::Result<(u64, Mapped)> {
        use std::io::{Seek, SeekFrom};
        let at = self.end;
        self.file.seek(SeekFrom::Start(at))?;
        self.file.write_all(bytes)?;
        let map = Mapped::new(&self.file, at, bytes.len())?;
        self.end = (at + bytes.len() as u64).next_multiple_of(ALIGN);
        Ok((at, map))
    }

    /// After a failed write: takes no more segments, and frees what was
    /// written of the last one, since a checkpoint may need the room.
    pub fn give_up(&mut self) {
        self.broken = true;
        let _ = self.file.set_len(self.end);
    }

    /// Maps a segment written before.
    pub fn map(&self, at: u64, len: usize) -> std::io::Result<Mapped> {
        if !at.is_multiple_of(ALIGN) || at + len as u64 > self.end {
            return Err(std::io::Error::other("segment outside the file"));
        }
        Mapped::new(&self.file, at, len)
    }

    /// Where the segments written so far end (for a checkpoint).
    pub fn end(&self) -> u64 {
        self.end
    }

    /// Makes sure what was written is on the disk.
    pub fn sync(&self) -> std::io::Result<()> {
        self.file.sync_data()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("qedo-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn segments_are_written_mapped_and_found_again() {
        let d = temp_dir("spill");
        let path = d.join("states.bin");
        let a: Vec<u8> = (0..1000u32).map(|i| i as u8).collect();
        let b: Vec<u8> = (0..70000u32).map(|i| (i * 7) as u8).collect();
        let mut s = Spill::open(&path, 0).unwrap();
        let (at_a, ma) = s.put(&a).unwrap();
        let (at_b, mb) = s.put(&b).unwrap();
        assert_eq!((at_a, at_b), (0, ALIGN));
        assert_eq!(ma.bytes(), &a[..]);
        assert_eq!(mb.bytes(), &b[..]);
        assert_eq!(s.end(), 3 * ALIGN);
        // A segment may end exactly at the end of the file.
        let (at_c, _) = s.put(&vec![5u8; ALIGN as usize]).unwrap();
        assert_eq!(s.end(), at_c + ALIGN);
        assert_eq!(s.map(at_c, ALIGN as usize).unwrap().bytes()[0], 5);
        assert!(s.map(at_c, ALIGN as usize + 1).is_err());
        s.sync().unwrap();
        let (_, empty) = s.put(&[]).unwrap();
        assert_eq!(s.end(), at_c + ALIGN, "nothing written");
        assert!(empty.bytes().is_empty());
        drop(s);
        // Reopened keeping only the first segment: the second is gone and
        // the next segment goes after the first.
        let mut s = Spill::open(&path, at_b).unwrap();
        assert_eq!(s.map(at_a, a.len()).unwrap().bytes(), &a[..]);
        assert!(s.map(at_b, b.len()).is_err());
        assert!(s.map(1, 1).is_err());
        let (at, m) = s.put(&b[..10]).unwrap();
        assert_eq!((at, m.bytes()), (ALIGN, &b[..10]));
        // Mappings outlive the file handle.
        drop(s);
        assert_eq!(ma.bytes(), &a[..]);
        assert!(Spill::open(&d.join("no/such/dir"), 0).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_claim_ends_with_its_owner() {
        let dir = temp_dir("claim");
        let first = claim(&dir).unwrap();
        let e = claim(&dir).err().unwrap();
        assert_eq!(e.to_string(), "another run is using this directory");
        // As a process that is just starting would.
        let copy = first.0.try_clone().unwrap();
        drop(first);
        claim(&dir).unwrap();
        drop(copy);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
