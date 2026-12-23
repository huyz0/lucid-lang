//! Long lists with one entry per state or step, which may live on disk.
//!
//! A [`Column`] grows only at the end. In memory it is a plain vector. With
//! `--disk`, [`Column::settle`] moves its entries to a file from time to
//! time and maps the file back read-only, so the system keeps only the
//! entries in use in memory.

use crate::checkpoint::{bad, In, Out};
use std::io;
#[cfg(unix)]
use std::path::Path;

/// Plain data: numbers without padding, for which every bit pattern is a
/// value.
///
/// # Safety
///
/// The type must consist of `u32` fields only and have a fixed layout.
pub unsafe trait Plain: Copy + Send + Sync + 'static {}

// SAFETY: one number.
unsafe impl Plain for u32 {}
// SAFETY: arrays have no padding and a fixed layout.
unsafe impl Plain for [u32; 3] {}

fn as_bytes<T: Plain>(v: &[T]) -> &[u8] {
    // SAFETY: `Plain` types have no padding, so every byte is initialised.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}

fn from_bytes<T: Plain>(b: &[u8]) -> &[T] {
    // SAFETY: every bit pattern is a value of a `Plain` type.
    let (before, all, after) = unsafe { b.align_to::<T>() };
    assert!(before.is_empty() && after.is_empty(), "whole entries");
    all
}

/// Entries are moved to disk this many at a time, or more.
#[cfg(unix)]
const SETTLE: usize = if cfg!(test) { 1 << 6 } else { 1 << 20 };

/// The part of a column that is on disk.
#[cfg(unix)]
struct Stored {
    file: std::fs::File,
    /// Writing failed, so entries stay in memory from now on.
    broken: bool,
    map: crate::disk::Mapped,
    /// The size and hash of each piece written, in bytes and in order.
    pieces: Vec<(u64, u64)>,
}

/// A list that grows at the end (see the module's description).
pub struct Column<T: Plain> {
    #[cfg(unix)]
    stored: Option<Stored>,
    /// The entries after the stored ones.
    tail: Vec<T>,
}

impl<T: Plain> Default for Column<T> {
    fn default() -> Self {
        Column {
            #[cfg(unix)]
            stored: None,
            tail: Vec::new(),
        }
    }
}

impl<T: Plain> Column<T> {
    /// The entries on disk.
    #[inline]
    fn head(&self) -> &[T] {
        #[cfg(unix)]
        if let Some(s) = &self.stored {
            return from_bytes(s.map.bytes());
        }
        &[]
    }

    pub fn len(&self) -> usize {
        self.head().len() + self.tail.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn get(&self, i: usize) -> Option<T> {
        let head = self.head();
        match i.checked_sub(head.len()) {
            None => Some(head[i]),
            Some(i) => self.tail.get(i).copied(),
        }
    }

    /// Some entries in a row. They must have been added between the same two
    /// calls of [`Column::settle`].
    #[inline]
    pub fn slice(&self, range: std::ops::Range<usize>) -> &[T] {
        let head = self.head();
        match range.start.checked_sub(head.len()) {
            None => &head[range],
            Some(start) => &self.tail[start..range.end - head.len()],
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        self.head().iter().chain(&self.tail).copied()
    }

    pub fn push(&mut self, x: T) {
        self.tail.push(x);
    }

    pub fn extend_from_slice(&mut self, xs: &[T]) {
        self.tail.extend_from_slice(xs);
    }

    /// The entries, of a column that is not on disk.
    pub fn into_vec(self) -> Vec<T> {
        assert!(self.head().is_empty(), "the column is on disk");
        self.tail
    }

    /// Removes the entries that are not on disk.
    pub fn clear(&mut self) {
        self.tail.clear();
    }

    /// Memory held, in bytes, without what is on disk.
    pub fn memory(&self) -> usize {
        self.tail.capacity() * size_of::<T>()
    }

    /// From now on, keeps entries in the (new) file `path`.
    #[cfg(unix)]
    pub fn store_in(&mut self, path: &Path) -> io::Result<()> {
        self.stored = Some(Stored {
            file: crate::disk::open(path, 0)?,
            broken: false,
            map: crate::disk::Mapped::empty(),
            pieces: Vec::new(),
        });
        Ok(())
    }

    /// Moves the entries to disk if there are enough of them (and the column
    /// has a file). After an error, new entries stay in memory.
    #[cfg(unix)]
    pub fn settle(&mut self) -> io::Result<()> {
        if self.tail.len() < SETTLE {
            return Ok(());
        }
        let Some(stored) = &mut self.stored else {
            return Ok(());
        };
        if stored.broken {
            return Ok(());
        }
        let file = &stored.file;
        let bytes = as_bytes(&self.tail);
        let at = stored.map.bytes().len();
        let write = || {
            use std::os::unix::fs::FileExt;
            file.write_all_at(bytes, at as u64)?;
            crate::disk::Mapped::new(file, 0, at + bytes.len())
        };
        match write() {
            Ok(map) => {
                stored
                    .pieces
                    .push((bytes.len() as u64, crate::store::hash(bytes)));
                // Dropping the old mapping also gives its memory back.
                stored.map = map;
                self.tail.clear();
                Ok(())
            }
            Err(e) => {
                stored.broken = true;
                // Free what was written of it: a checkpoint may need the room.
                let _ = stored.file.set_len(at as u64);
                Err(e)
            }
        }
    }

    /// Writes the column to a checkpoint: what is on disk by size and hash
    /// (the file is flushed first), the rest in full.
    pub fn save<W: io::Write>(&self, o: &mut Out<W>) -> io::Result<()> {
        #[cfg(unix)]
        if let Some(s) = &self.stored {
            s.file.sync_data()?;
            o.bool(true)?;
            o.u64s(
                &s.pieces
                    .iter()
                    .flat_map(|&(n, h)| [n, h])
                    .collect::<Vec<_>>(),
            )?;
            return o.bytes(as_bytes(&self.tail));
        }
        o.bool(false)?;
        o.bytes(as_bytes(&self.tail))
    }

    /// Reads a column written by [`Column::save`], with its file (if it had
    /// one) at `path`.
    pub fn load<R: io::Read>(i: &mut In<R>, path: &std::path::Path) -> io::Result<Column<T>> {
        let mut c = Column::default();
        if i.bool()? {
            #[cfg(unix)]
            {
                let pieces: Vec<(u64, u64)> = i
                    .u64s()?
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&[n, h]| (n, h))
                    .collect();
                let size: u64 = pieces.iter().map(|&(n, _)| n).sum();
                let file = crate::disk::open(path, size)?;
                let map = crate::disk::Mapped::new(&file, 0, size as usize)?;
                let mut rest = map.bytes();
                for &(n, h) in &pieces {
                    let (piece, after) = rest.split_at(n as usize);
                    if crate::store::hash(piece) != h {
                        return Err(bad("state file changed"));
                    }
                    rest = after;
                }
                c.stored = Some(Stored {
                    file,
                    broken: false,
                    map,
                    pieces,
                });
            }
            #[cfg(not(unix))]
            return Err(bad(&format!("no {}", path.display())));
        }
        let tail = i.bytes()?;
        let (entries, rest) = tail.as_chunks::<4>();
        let words: Vec<u32> = entries.iter().map(|&b| u32::from_ne_bytes(b)).collect();
        if !rest.is_empty() || !size_of_val(&words[..]).is_multiple_of(size_of::<T>()) {
            return Err(bad("column"));
        }
        c.tail = from_bytes(as_bytes(&words)).to_vec();
        Ok(c)
    }
}

impl<T: Plain> std::ops::Index<usize> for Column<T> {
    type Output = T;
    #[inline]
    fn index(&self, i: usize) -> &T {
        let head = self.head();
        match i.checked_sub(head.len()) {
            None => &head[i],
            Some(i) => &self.tail[i],
        }
    }
}

impl<T: Plain + PartialEq> PartialEq for Column<T> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl<T: Plain + std::fmt::Debug> std::fmt::Debug for Column<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved<T: Plain>(c: &Column<T>) -> Vec<u8> {
        let mut o = Out::new(Vec::new());
        c.save(&mut o).unwrap();
        o.finish().unwrap()
    }

    #[test]
    fn a_column_in_memory_is_a_list() {
        let mut c = Column::default();
        assert!(c.is_empty() && c.get(0).is_none());
        assert_eq!(c.memory(), 0);
        c.push([1, 2, 3]);
        c.extend_from_slice(&[[4, 5, 6], [7, 8, 9]]);
        assert!(!c.is_empty());
        assert_eq!((c.len(), c[1], c.get(2)), (3, [4, 5, 6], Some([7, 8, 9])));
        assert_eq!(c.get(3), None);
        assert_eq!(c.slice(1..3), [[4, 5, 6], [7, 8, 9]]);
        assert_eq!(c.memory(), c.tail.capacity() * 12);
        assert_eq!(format!("{c:?}"), "[[1, 2, 3], [4, 5, 6], [7, 8, 9]]");
        let nowhere = std::path::Path::new("/no/such/file");
        let data = saved(&c);
        let back = Column::load(&mut In(&data[..]), nowhere).unwrap();
        assert_eq!(back, c);
        // Seven numbers are not a whole number of triples, nor three bytes
        // a whole number of numbers.
        for (bytes, ok) in [(0, true), (3, false), (28, false), (24, true)] {
            let mut o = Out::new(Vec::new());
            o.bool(false).unwrap();
            o.bytes(&vec![1; bytes]).unwrap();
            let data = o.finish().unwrap();
            let r = Column::<[u32; 3]>::load(&mut In(&data[..]), nowhere);
            assert_eq!(r.is_ok(), ok, "{bytes}");
        }
        c.clear();
        assert!(c.is_empty());
        assert_ne!(back, c);
        assert_eq!(back.into_vec().len(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn a_column_moves_to_its_file_and_comes_back() {
        let d = crate::disk::tests::temp_dir("column");
        let path = d.join("c.bin");
        std::fs::write(&path, "from an older run").unwrap();
        let mut c = Column::default();
        // Without a file, nothing moves.
        c.extend_from_slice(&[7; SETTLE]);
        c.settle().unwrap();
        assert_eq!(c.tail.len(), SETTLE);
        c.clear();
        c.store_in(&path).unwrap();
        assert!(c.is_empty() && saved(&c).len() < 50);
        let entry = |i: u32| [i, i * 3, !i];
        let mut c = Column::default();
        c.store_in(&path).unwrap();
        let mut n = 0;
        // The first settling has one entry too few.
        for (more, on_disk) in [
            (SETTLE - 1, 0),
            (1, SETTLE),
            (5, SETTLE),
            (SETTLE + 9, 2 * SETTLE + 14),
            (3, 2 * SETTLE + 14),
        ] {
            for _ in 0..more {
                c.push(entry(n));
                n += 1;
            }
            c.settle().unwrap();
            assert_eq!(c.head().len(), on_disk);
            assert_eq!(c.len(), n as usize);
            for i in 0..n {
                assert_eq!(c[i as usize], entry(i));
                assert_eq!(c.get(i as usize), Some(entry(i)));
            }
            assert!(c.iter().eq((0..n).map(entry)));
        }
        assert_eq!(
            std::fs::metadata(&path).unwrap().len(),
            12 * c.head().len() as u64
        );
        let stored = c.head().len();
        assert_eq!(c.slice(3..5), [entry(3), entry(4)]);
        assert_eq!(c.slice(stored..stored + 2)[1], entry(stored as u32 + 1));
        // The checkpoint has only the last three entries; what was written
        // after it is dropped.
        let data = saved(&c);
        assert!(data.len() < 150, "{}", data.len());
        c.extend_from_slice(&[[0; 3]; SETTLE]);
        c.settle().unwrap();
        assert_eq!(c.tail.len(), 0);
        let mut back = Column::load(&mut In(&data[..]), &path).unwrap();
        assert!(back.iter().eq((0..n).map(entry)));
        // It carries on in the same file.
        back.extend_from_slice(&[entry(n); SETTLE]);
        back.settle().unwrap();
        assert_eq!((back.tail.len(), back.len()), (0, n as usize + SETTLE));
        assert_eq!(back[n as usize - 1], entry(n - 1));
        assert_eq!(back[n as usize], entry(n));
        // A file that changed since is refused, in any of its pieces.
        let good = std::fs::read(&path).unwrap();
        for at in [0, 12 * stored - 1] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            std::fs::write(&path, &bad).unwrap();
            assert!(Column::<[u32; 3]>::load(&mut In(&data[..]), &path).is_err());
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn entries_stay_in_memory_after_an_error() {
        let d = crate::disk::tests::temp_dir("column-error");
        let path = d.join("c.bin");
        let mut c = Column::default();
        assert!(c.store_in(&d).is_err(), "a directory is no file");
        c.store_in(&path).unwrap();
        c.extend_from_slice(&[1; SETTLE]);
        c.settle().unwrap();
        // Opened only for reading, the file refuses the next piece.
        c.stored.as_mut().unwrap().file = std::fs::File::open(&path).unwrap();
        c.extend_from_slice(&[2; SETTLE]);
        assert!(c.settle().is_err());
        c.settle().expect("the error is reported once");
        c.push(3);
        assert_eq!((c.len(), c.tail.len()), (2 * SETTLE + 1, SETTLE + 1));
        assert_eq!((c[SETTLE - 1], c[SETTLE], c[2 * SETTLE]), (1, 2, 3));
        let data = saved(&c);
        assert_eq!(Column::load(&mut In(&data[..]), &path).unwrap(), c);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    #[should_panic(expected = "the column is on disk")]
    fn a_column_on_disk_is_no_vector() {
        let d = crate::disk::tests::temp_dir("column-vector");
        let mut c = Column::default();
        c.store_in(&d.join("c.bin")).unwrap();
        c.extend_from_slice(&[1; SETTLE]);
        c.settle().unwrap();
        std::fs::remove_dir_all(&d).unwrap();
        c.into_vec();
    }
}
