//! A small binary format for checkpoints: little-endian numbers,
//! length-prefixed lists, and values in the store's encoding. The file ends
//! with a checksum of everything before it, which [`verify`] checks before
//! anything is read, so the readers below need only guard against a
//! checkpoint of another version or a file cut short.

use crate::eval::EvalError;
use crate::ir::Event;
use crate::value::Value;
use std::io::{self, Read, Write};

/// The first bytes of a checkpoint (the last byte is the format version).
pub const MAGIC: &[u8; 8] = b"QEDOCHK\x04";

/// FNV-1a, byte by byte, so it does not depend on how writes are split.
#[derive(Clone, Copy)]
struct Sum(u64);

impl Sum {
    fn new() -> Sum {
        Sum(0xcbf2_9ce4_8422_2325)
    }
    fn add(&mut self, b: &[u8]) {
        for &x in b {
            self.0 = (self.0 ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// Writes checkpoint data.
pub struct Out<W: Write> {
    w: W,
    sum: Sum,
}

impl<W: Write> Out<W> {
    pub fn new(w: W) -> Out<W> {
        Out { w, sum: Sum::new() }
    }

    fn put(&mut self, b: &[u8]) -> io::Result<()> {
        self.sum.add(b);
        self.w.write_all(b)
    }

    /// Writes the checksum and returns the writer.
    pub fn finish(mut self) -> io::Result<W> {
        let s = self.sum.0;
        self.w.write_all(&s.to_le_bytes())?;
        Ok(self.w)
    }

    pub fn u8(&mut self, v: u8) -> io::Result<()> {
        self.put(&[v])
    }
    pub fn bool(&mut self, v: bool) -> io::Result<()> {
        self.u8(v as u8)
    }
    pub fn u32(&mut self, v: u32) -> io::Result<()> {
        self.put(&v.to_le_bytes())
    }
    pub fn u64(&mut self, v: u64) -> io::Result<()> {
        self.put(&v.to_le_bytes())
    }
    pub fn len(&mut self, n: usize) -> io::Result<()> {
        self.u64(n as u64)
    }
    pub fn bytes(&mut self, b: &[u8]) -> io::Result<()> {
        self.len(b.len())?;
        self.put(b)
    }
    pub fn str(&mut self, s: &str) -> io::Result<()> {
        self.bytes(s.as_bytes())
    }
    /// A list of numbers, written in blocks (far faster than one by one).
    pub fn u32s(&mut self, v: &[u32]) -> io::Result<()> {
        self.u32s_from(v.len(), v.iter().copied())
    }
    /// [`Out::u32s`] for the `n` numbers of `it`.
    pub fn u32s_from(&mut self, n: usize, it: impl Iterator<Item = u32>) -> io::Result<()> {
        self.len(n)?;
        let mut buf = Vec::with_capacity(4096 * 4);
        let mut count = 0;
        for x in it {
            buf.extend_from_slice(&x.to_le_bytes());
            count += 1;
            if buf.len() == buf.capacity() {
                self.put(&buf)?;
                buf.clear();
            }
        }
        assert_eq!(count, n, "as many numbers as announced");
        self.put(&buf)
    }
    pub fn u64s(&mut self, v: &[u64]) -> io::Result<()> {
        self.len(v.len())?;
        let mut buf = Vec::with_capacity(4096 * 8);
        for chunk in v.chunks(4096) {
            buf.clear();
            for x in chunk {
                buf.extend_from_slice(&x.to_le_bytes());
            }
            self.put(&buf)?;
        }
        Ok(())
    }
    pub fn opt_u32(&mut self, v: Option<u32>) -> io::Result<()> {
        match v {
            Some(x) => {
                self.bool(true)?;
                self.u32(x)
            }
            None => self.bool(false),
        }
    }
    pub fn value(&mut self, v: &Value) -> io::Result<()> {
        let mut b = Vec::new();
        crate::store::encode(std::slice::from_ref(v), &one(), &mut b);
        self.bytes(&b)
    }
    pub fn error(&mut self, e: &EvalError) -> io::Result<()> {
        self.str(&e.message)?;
        self.u32(e.span.start)?;
        self.u32(e.span.end)?;
        self.bool(e.int_bound)
    }
    pub fn event(&mut self, e: &Event) -> io::Result<()> {
        let (tag, who) = match e {
            Event::Step { who, .. } => (0, who),
            Event::Send { who, .. } => (1, who),
            Event::Receive { who, .. } => (2, who),
        };
        self.u8(tag)?;
        match who {
            Some((a, c)) => {
                self.bool(true)?;
                self.u32(*a)?;
                self.u32(*c)?;
            }
            None => self.bool(false)?,
        }
        match e {
            Event::Step { name, at, .. } => {
                self.u32(*name)?;
                self.u32(*at)
            }
            Event::Send { msg, .. } | Event::Receive { msg, .. } => self.value(msg),
        }
    }
}

/// The layout of a single value.
fn one() -> crate::store::Layout {
    crate::store::Layout::new(1, &[])
}

/// Checks that `r` holds data and then the checksum [`Out::finish`] wrote.
pub fn verify(mut r: impl Read) -> io::Result<()> {
    let mut sum = Sum::new();
    let mut buf = vec![0u8; 1 << 16];
    // The last 8 bytes read so far are held back: they may be the checksum.
    let mut tail: Vec<u8> = Vec::new();
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        tail.extend_from_slice(&buf[..n]);
        let cut = tail.len().saturating_sub(8);
        sum.add(&tail[..cut]);
        tail.drain(..cut);
    }
    if tail[..] != sum.0.to_le_bytes() {
        return Err(bad("checksum"));
    }
    Ok(())
}

/// Reads checkpoint data (checked first with [`verify`]).
pub struct In<R: Read>(pub R);

pub fn bad(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("damaged checkpoint ({what})"),
    )
}

impl<R: Read> In<R> {
    fn array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut b = [0; N];
        self.0.read_exact(&mut b)?;
        Ok(b)
    }
    pub fn u8(&mut self) -> io::Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    pub fn bool(&mut self) -> io::Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(bad("flag")),
        }
    }
    pub fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    pub fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    /// A length, at most `max` (so a damaged file cannot ask for huge
    /// allocations).
    pub fn len(&mut self, max: u64) -> io::Result<usize> {
        let n = self.u64()?;
        if n > max {
            return Err(bad("length"));
        }
        Ok(n as usize)
    }
    /// Reads `n` bytes, growing the buffer as data arrives rather than
    /// trusting `n` up front.
    fn exactly(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut v = Vec::new();
        (&mut self.0).take(n as u64).read_to_end(&mut v)?;
        if v.len() != n {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(v)
    }
    pub fn bytes(&mut self) -> io::Result<Vec<u8>> {
        let n = self.len(u64::MAX)?;
        self.exactly(n)
    }
    pub fn str(&mut self) -> io::Result<String> {
        String::from_utf8(self.bytes()?).map_err(|_| bad("text"))
    }
    pub fn u32s(&mut self) -> io::Result<Vec<u32>> {
        let n = self.len(u64::MAX / 4)?;
        let b = self.exactly(n * 4)?;
        Ok(b.as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect())
    }
    pub fn u64s(&mut self) -> io::Result<Vec<u64>> {
        let n = self.len(u64::MAX / 8)?;
        let b = self.exactly(n * 8)?;
        Ok(b.as_chunks::<8>()
            .0
            .iter()
            .map(|c| u64::from_le_bytes(*c))
            .collect())
    }
    /// A list written as [`Out::u32s_from`] of three numbers each.
    pub fn triples(&mut self) -> io::Result<Vec<(u32, u32, u32)>> {
        let v = self.u32s()?;
        let (t, rest) = v.as_chunks::<3>();
        if !rest.is_empty() {
            return Err(bad("triples"));
        }
        Ok(t.iter().map(|&[a, b, c]| (a, b, c)).collect())
    }
    pub fn opt_u32(&mut self) -> io::Result<Option<u32>> {
        Ok(if self.bool()? {
            Some(self.u32()?)
        } else {
            None
        })
    }
    pub fn value(&mut self) -> io::Result<Value> {
        let b = self.bytes()?;
        if b.is_empty() {
            return Err(bad("value"));
        }
        Ok(crate::store::decode(&b, &one()).remove(0))
    }
    pub fn error(&mut self) -> io::Result<EvalError> {
        let message = self.str()?;
        let start = self.u32()?;
        let end = self.u32()?;
        Ok(EvalError {
            message,
            span: qedo_core::Span { start, end },
            int_bound: self.bool()?,
        })
    }
    pub fn event(&mut self) -> io::Result<Event> {
        let tag = self.u8()?;
        let who = if self.bool()? {
            Some((self.u32()?, self.u32()?))
        } else {
            None
        };
        Ok(match tag {
            0 => Event::Step {
                who,
                name: self.u32()?,
                at: self.u32()?,
            },
            1 => Event::Send {
                who,
                msg: self.value()?,
            },
            2 => Event::Receive {
                who,
                msg: self.value()?,
            },
            _ => return Err(bad("event")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qedo_core::Span;

    #[test]
    fn everything_reads_back() {
        let mut o = Out::new(Vec::new());
        let msg = Value::list(vec![Value::Int(-3), Value::Bool(true), Value::None]);
        let events = [
            Event::Step {
                who: Some((1, 2)),
                name: 7,
                at: 3,
            },
            Event::Send {
                who: None,
                msg: msg.clone(),
            },
            Event::Receive {
                who: Some((0, 9)),
                msg: Value::Int(5),
            },
        ];
        let err = EvalError {
            message: "boom ✗".into(),
            span: Span { start: 3, end: 9 },
            int_bound: true,
        };
        let big: Vec<u32> = (0..5_000).map(|i| i * 3).collect();
        let bigger: Vec<u64> = (0..4_100).map(|i| u64::MAX - i).collect();
        o.u8(200).unwrap();
        o.bool(true).unwrap();
        o.bool(false).unwrap();
        o.u32(0xDEAD_BEEF).unwrap();
        o.u64(u64::MAX - 1).unwrap();
        o.str("hello").unwrap();
        o.u32s(&big).unwrap();
        o.u64s(&bigger).unwrap();
        o.opt_u32(Some(4)).unwrap();
        o.opt_u32(None).unwrap();
        o.value(&msg).unwrap();
        o.error(&err).unwrap();
        for e in &events {
            o.event(e).unwrap();
        }
        let mut data = o.finish().unwrap();
        verify(&data[..]).unwrap();
        let sum = data.split_off(data.len() - 8);
        let mut i = In(&data[..]);
        assert_eq!(i.u8().unwrap(), 200);
        assert!(i.bool().unwrap());
        assert!(!i.bool().unwrap());
        assert_eq!(i.u32().unwrap(), 0xDEAD_BEEF);
        assert_eq!(i.u64().unwrap(), u64::MAX - 1);
        assert_eq!(i.str().unwrap(), "hello");
        assert_eq!(i.u32s().unwrap(), big);
        assert_eq!(i.u64s().unwrap(), bigger);
        assert_eq!(i.opt_u32().unwrap(), Some(4));
        assert_eq!(i.opt_u32().unwrap(), None);
        assert_eq!(i.value().unwrap(), msg);
        let e = i.error().unwrap();
        assert_eq!(
            (e.message.as_str(), e.span, e.int_bound),
            ("boom ✗", err.span, true)
        );
        for e in &events {
            assert_eq!(&i.event().unwrap(), e);
        }
        assert!(i.u8().is_err(), "nothing left");
        // Every cut-short prefix fails cleanly.
        // (Every prefix that ends inside the small parts, and a few within
        // the long lists, which are read in one go.)
        let cuts = (0..60)
            .chain((60..data.len()).step_by(997))
            .chain(data.len() - 60..data.len());
        for n in cuts {
            let mut i = In(&data[..n]);
            let all = (|| -> io::Result<()> {
                i.u8()?;
                i.bool()?;
                i.bool()?;
                i.u32()?;
                i.u64()?;
                i.str()?;
                i.u32s()?;
                i.u64s()?;
                i.opt_u32()?;
                i.opt_u32()?;
                i.value()?;
                i.error()?;
                for _ in 0..3 {
                    i.event()?;
                }
                Ok(())
            })();
            assert!(all.is_err(), "{n}");
        }
        // Any changed byte, or a missing one, fails the checksum.
        data.extend_from_slice(&sum);
        for k in [0, 1, data.len() / 2, data.len() - 9, data.len() - 1] {
            let mut d = data.clone();
            d[k] ^= 0x10;
            assert!(verify(&d[..]).is_err(), "{k}");
        }
        assert!(verify(&data[1..]).is_err());
        assert!(verify(&data[..7]).is_err());
        assert!(verify(&[][..]).is_err());
        verify(&Out::new(Vec::new()).finish().unwrap()[..]).unwrap();
    }

    #[test]
    fn damage_is_reported() {
        let kind = |r: io::Result<()>| r.unwrap_err().kind();
        assert_eq!(
            kind(In(&[2u8][..]).bool().map(drop)),
            io::ErrorKind::InvalidData
        );
        assert_eq!(In(&10u64.to_le_bytes()[..]).len(10).unwrap(), 10);
        let huge = u64::MAX.to_le_bytes();
        assert_eq!(
            kind(In(&huge[..]).len(10).map(drop)),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            kind(In(&huge[..]).u32s().map(drop)),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            kind(In(&huge[..]).u64s().map(drop)),
            io::ErrorKind::InvalidData
        );
        let written = |f: &dyn Fn(&mut Out<Vec<u8>>)| {
            let mut o = Out::new(Vec::new());
            f(&mut o);
            o.w
        };
        let d = written(&|o| o.bytes(&[0xFF, 0xFE]).unwrap());
        assert_eq!(kind(In(&d[..]).str().map(drop)), io::ErrorKind::InvalidData);
        let d = written(&|o| o.bytes(&[]).unwrap());
        assert_eq!(
            kind(In(&d[..]).value().map(drop)),
            io::ErrorKind::InvalidData
        );
        let d = written(&|o| {
            o.u8(3).unwrap();
            o.bool(false).unwrap();
        });
        assert_eq!(
            kind(In(&d[..]).event().map(drop)),
            io::ErrorKind::InvalidData
        );
    }
}
