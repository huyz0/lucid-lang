//! Compact storage for explored states.
//!
//! A state is a slice of [`Value`]s; kept as values it costs about a
//! kilobyte (16-byte values, reference counts, tree nodes for sets and maps).
//! The store keeps each state instead as a short byte string (`encode`):
//! one byte for small numbers, booleans and `none`, lengths before
//! collections. The strings live in large segments, so storing a state is a
//! copy into a buffer, and a state is compared with a `memcmp`.
//!
//! States are found again by a hash table of 8-byte entries (`Table`) that
//! holds the upper half of each state's hash beside its number, so a lookup
//! touches the stored bytes only when the hashes agree. Hashes are computed
//! when a state is encoded, which happens on the worker threads; the table
//! itself is only touched by the thread that numbers states.

use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const FALSE: u8 = 0;
const TRUE: u8 = 1;
const NONE: u8 = 2;
const INT: u8 = 3;
const SYM: u8 = 4;
const VARIANT: u8 = 5;
const ACTOR: u8 = 6;
const TUPLE: u8 = 7;
const RECORD: u8 = 8;
const SET: u8 = 9;
const LIST: u8 = 10;
const MAP: u8 = 11;
/// Tags from here on are numbers by themselves: `SMALL + 16` is 0.
const SMALL: u8 = 12;
const SMALL_ZERO: i64 = 16;
const SMALL_MIN: i64 = -SMALL_ZERO;
const SMALL_MAX: i64 = (u8::MAX - SMALL) as i64 - SMALL_ZERO;

fn put_varint(out: &mut Vec<u8>, mut x: u64) {
    while x >= 0x80 {
        out.push((x as u8) | 0x80);
        x >>= 7;
    }
    out.push(x as u8);
}

fn put_value(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Bool(false) => out.push(FALSE),
        Value::Bool(true) => out.push(TRUE),
        Value::None => out.push(NONE),
        Value::Int(i) if (SMALL_MIN..=SMALL_MAX).contains(i) => {
            out.push((i + SMALL_ZERO) as u8 + SMALL)
        }
        Value::Int(i) => {
            out.push(INT);
            // Zig-zag, so small negative numbers stay short.
            put_varint(out, ((i << 1) ^ (i >> 63)) as u64);
        }
        Value::Sym(s) => {
            out.push(SYM);
            put_varint(out, *s as u64);
        }
        Value::Variant(s, fields) => {
            out.push(VARIANT);
            put_varint(out, *s as u64);
            put_varint(out, fields.len() as u64);
            for f in fields.iter() {
                put_value(out, f);
            }
        }
        Value::Actor(a, c) => {
            out.push(ACTOR);
            put_varint(out, *a as u64);
            put_varint(out, *c as u64);
        }
        Value::Tuple(xs) => put_seq(out, TUPLE, xs.iter()),
        Value::List(xs) => put_seq(out, LIST, xs.iter()),
        Value::Set(xs) => put_seq(out, SET, xs.iter()),
        Value::Record(fields) => {
            out.push(RECORD);
            put_varint(out, fields.len() as u64);
            for (f, x) in fields.iter() {
                put_varint(out, *f as u64);
                put_value(out, x);
            }
        }
        Value::Map(m) => {
            out.push(MAP);
            put_varint(out, m.len() as u64);
            for (k, x) in m.iter() {
                put_value(out, k);
                put_value(out, x);
            }
        }
    }
}

fn put_seq<'a>(out: &mut Vec<u8>, tag: u8, xs: impl ExactSizeIterator<Item = &'a Value>) {
    out.push(tag);
    put_varint(out, xs.len() as u64);
    for x in xs {
        put_value(out, x);
    }
}

/// Appends the encoding of a state to `out`. Equal states have equal
/// encodings and different states different ones, because sets, maps and
/// records keep their elements in a fixed order.
pub fn encode(state: &[Value], out: &mut Vec<u8>) {
    for v in state {
        put_value(out, v);
    }
}

/// The encoding of a state, slot by slot, so that the states after a step,
/// which share most slots with the state before, are encoded by copying the
/// unchanged slots' bytes.
pub struct SlotBytes<'a> {
    state: &'a [Value],
    bytes: Vec<u8>,
    /// `bytes[ends[i - 1]..ends[i]]` encodes slot `i`.
    ends: Vec<usize>,
}

impl<'a> SlotBytes<'a> {
    pub fn new(state: &'a [Value]) -> SlotBytes<'a> {
        let mut bytes = Vec::new();
        let mut ends = Vec::with_capacity(state.len());
        for v in state {
            put_value(&mut bytes, v);
            ends.push(bytes.len());
        }
        SlotBytes { state, bytes, ends }
    }

    /// Appends the encoding of `next` (a state with the same slots) to `out`.
    pub fn encode_next(&self, next: &[Value], out: &mut Vec<u8>) {
        let mut start = 0;
        for (i, v) in next.iter().enumerate() {
            let end = self.ends[i];
            if same(&self.state[i], v) {
                out.extend_from_slice(&self.bytes[start..end]);
            } else {
                put_value(out, v);
            }
            start = end;
        }
    }
}

/// Cheaply known to be equal: equal plain values, or collections that
/// share their storage (a step copies the state, so unchanged collections
/// still share it). `false` only means "not known".
#[inline]
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Variant(x, p), Value::Variant(y, q)) => x == y && Arc::ptr_eq(p, q),
        (Value::Tuple(p), Value::Tuple(q)) | (Value::List(p), Value::List(q)) => Arc::ptr_eq(p, q),
        (Value::Record(p), Value::Record(q)) => Arc::ptr_eq(p, q),
        (Value::Set(p), Value::Set(q)) => Arc::ptr_eq(p, q),
        (Value::Map(p), Value::Map(q)) => Arc::ptr_eq(p, q),
        (Value::Bool(_) | Value::Int(_) | Value::None | Value::Sym(_) | Value::Actor(..), _) => {
            a == b
        }
        _ => false,
    }
}

/// Reads values written by [`encode`]. The bytes always come from `encode`,
/// so a malformed string is a bug, and reading past the end panics.
struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    #[inline]
    fn byte(&mut self) -> u8 {
        let b = self.bytes[self.pos];
        self.pos += 1;
        b
    }

    #[inline]
    fn varint(&mut self) -> u64 {
        let mut x = 0u64;
        let mut shift = 0;
        loop {
            let b = self.byte();
            x |= ((b & 0x7f) as u64) << shift;
            if b < 0x80 {
                return x;
            }
            shift += 7;
        }
    }

    fn many(&mut self) -> Vec<Value> {
        let n = self.varint() as usize;
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(self.value());
        }
        v
    }

    fn value(&mut self) -> Value {
        match self.byte() {
            FALSE => Value::Bool(false),
            TRUE => Value::Bool(true),
            NONE => Value::None,
            INT => {
                let z = self.varint();
                Value::Int(((z >> 1) as i64) ^ -((z & 1) as i64))
            }
            SYM => Value::Sym(self.varint() as u32),
            VARIANT => {
                let s = self.varint() as u32;
                Value::Variant(s, Arc::new(self.many()))
            }
            ACTOR => {
                let a = self.varint() as u32;
                Value::Actor(a, self.varint() as u32)
            }
            TUPLE => Value::Tuple(Arc::new(self.many())),
            LIST => Value::List(Arc::new(self.many())),
            // Elements were written in order, so building the set from the
            // sorted sequence is linear.
            SET => Value::Set(Arc::new(self.many().into_iter().collect::<BTreeSet<_>>())),
            RECORD => {
                let n = self.varint() as usize;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    let f = self.varint() as u32;
                    v.push((f, self.value()));
                }
                Value::Record(Arc::new(v))
            }
            MAP => {
                let n = self.varint() as usize;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    let k = self.value();
                    v.push((k, self.value()));
                }
                Value::Map(Arc::new(v.into_iter().collect::<BTreeMap<_, _>>()))
            }
            small => Value::Int((small - SMALL) as i64 - SMALL_ZERO),
        }
    }
}

/// Decodes a state of `slots` values.
pub fn decode(bytes: &[u8], slots: usize) -> Vec<Value> {
    let mut r = Reader { bytes, pos: 0 };
    let mut out = Vec::with_capacity(slots);
    for _ in 0..slots {
        out.push(r.value());
    }
    debug_assert_eq!(r.pos, bytes.len(), "a state decodes to its whole encoding");
    out
}

/// The hash of an encoded state: 64-bit multiply-xor over 8-byte words in
/// four independent lanes (so the multiplications overlap in the pipeline
/// and the compiler can vectorise the loop), folded at the end.
pub fn hash(bytes: &[u8]) -> u64 {
    const K: [u64; 4] = [
        0x9E37_79B9_7F4A_7C15,
        0xC2B2_AE3D_27D4_EB4F,
        0x1656_67B1_9E37_79F9,
        0x85EB_CA77_C2B2_AE63,
    ];
    let mut lanes = [0x2545_F491_4F6C_DD1D ^ bytes.len() as u64, K[0], K[1], K[2]];
    let (blocks, rest) = bytes.as_chunks::<32>();
    for b in blocks {
        for (i, lane) in lanes.iter_mut().enumerate() {
            let w = u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().expect("8 bytes"));
            *lane = (*lane ^ w).wrapping_mul(K[i]).rotate_left(29);
        }
    }
    let (words, tail) = rest.as_chunks::<8>();
    for (i, w) in words.iter().enumerate() {
        lanes[i] = (lanes[i] ^ u64::from_le_bytes(*w))
            .wrapping_mul(K[i])
            .rotate_left(29);
    }
    let mut last = [0u8; 8];
    last[..tail.len()].copy_from_slice(tail);
    lanes[3] = (lanes[3] ^ u64::from_le_bytes(last)).wrapping_mul(K[3]);
    let mut h =
        lanes[0] ^ lanes[1].rotate_left(17) ^ lanes[2].rotate_left(31) ^ lanes[3].rotate_left(47);
    // Final mix (from SplitMix64), so every input bit reaches the top half,
    // which the table uses for both position and tag.
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Open-addressing hash table from state hashes to state numbers. Each entry
/// is `tag << 32 | (number + 1)`, with `tag` the upper half of the hash and
/// 0 for an empty entry. The position comes from the tag too, so growing the
/// table needs no stored hashes.
struct Table {
    entries: Vec<u64>,
    len: usize,
}

impl Table {
    fn new() -> Table {
        Table {
            entries: vec![0; 1024],
            len: 0,
        }
    }

    #[inline]
    fn mask(&self) -> usize {
        self.entries.len() - 1
    }

    /// The number of a state with hash `h` for which `same` holds, or the
    /// entry where it would go.
    #[inline]
    fn find(&self, h: u64, mut same: impl FnMut(u32) -> bool) -> Result<u32, usize> {
        let tag = h >> 32;
        let mask = self.mask();
        let mut pos = tag as usize & mask;
        loop {
            // SAFETY: `pos` is masked to the table's length, a power of two.
            let e = unsafe { *self.entries.get_unchecked(pos) };
            if e == 0 {
                return Err(pos);
            }
            if e >> 32 == tag {
                let id = (e as u32).wrapping_sub(1);
                if same(id) {
                    return Ok(id);
                }
            }
            pos = (pos + 1) & mask;
        }
    }

    /// Puts a new entry at `pos` (from [`Table::find`]); grows the table
    /// when it is three quarters full.
    fn put(&mut self, pos: usize, h: u64, id: u32) {
        self.entries[pos] = (h >> 32) << 32 | (id as u64 + 1);
        self.len += 1;
        if self.len * 4 >= self.entries.len() * 3 {
            self.grow();
        }
    }

    fn grow(&mut self) {
        let bigger = vec![0; self.entries.len() * 2];
        let old = std::mem::replace(&mut self.entries, bigger);
        let mask = self.mask();
        for e in old.into_iter().filter(|&e| e != 0) {
            let mut pos = (e >> 32) as usize & mask;
            while self.entries[pos] != 0 {
                pos = (pos + 1) & mask;
            }
            self.entries[pos] = e;
        }
    }

    fn bytes(&self) -> usize {
        self.entries.len() * 8
    }
}

/// Segments hold 64 MiB of encoded states; a state never spans two.
const SEGMENT: usize = 1 << 26;

/// Every explored state, numbered in the order they were added.
pub struct StateStore {
    slots: usize,
    segments: Vec<Vec<u8>>,
    /// Per state: its segment, and where it starts and ends there.
    spans: Vec<(u32, u32, u32)>,
    table: Table,
}

impl StateStore {
    /// An empty store for states of `slots` values.
    pub fn new(slots: usize) -> StateStore {
        StateStore {
            slots,
            segments: vec![],
            spans: vec![],
            table: Table::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The encoding of state `i`.
    #[inline]
    pub fn bytes(&self, i: u32) -> &[u8] {
        let (seg, start, end) = self.spans[i as usize];
        &self.segments[seg as usize][start as usize..end as usize]
    }

    /// State `i`, decoded.
    pub fn get(&self, i: u32) -> Arc<[Value]> {
        decode(self.bytes(i), self.slots).into()
    }

    /// The number of the state encoded as `bytes` (with hash `h`), if stored.
    pub fn find(&self, bytes: &[u8], h: u64) -> Option<u32> {
        self.table.find(h, |id| self.bytes(id) == bytes).ok()
    }

    /// The number of the state encoded as `bytes` (with hash `h`), and
    /// whether it was added now.
    pub fn insert(&mut self, bytes: &[u8], h: u64) -> (u32, bool) {
        let pos = {
            let segments = &self.segments;
            let spans = &self.spans;
            let same = |id: u32| {
                let (seg, start, end) = spans[id as usize];
                &segments[seg as usize][start as usize..end as usize] == bytes
            };
            match self.table.find(h, same) {
                Ok(id) => return (id, false),
                Err(pos) => pos,
            }
        };
        let id = self.spans.len() as u32;
        let fits = self
            .segments
            .last()
            .is_some_and(|s| s.capacity() - s.len() >= bytes.len());
        if !fits {
            self.segments
                .push(Vec::with_capacity(SEGMENT.max(bytes.len())));
        }
        let seg = self.segments.len() - 1;
        let buf = &mut self.segments[seg];
        let start = buf.len();
        buf.extend_from_slice(bytes);
        self.spans
            .push((seg as u32, start as u32, (start + bytes.len()) as u32));
        self.table.put(pos, h, id);
        (id, true)
    }

    /// Memory held, in bytes (for statistics).
    pub fn memory(&self) -> usize {
        self.segments.iter().map(|s| s.capacity()).sum::<usize>()
            + self.spans.capacity() * 12
            + self.table.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Value> {
        vec![
            Value::Bool(false),
            Value::Bool(true),
            Value::None,
            Value::Int(0),
            Value::Int(SMALL_MIN),
            Value::Int(SMALL_MAX),
            Value::Int(SMALL_MIN - 1),
            Value::Int(SMALL_MAX + 1),
            Value::Int(i64::MIN),
            Value::Int(i64::MAX),
            Value::Sym(300),
            Value::Variant(7, Arc::new(vec![Value::Int(1), Value::None])),
            Value::Actor(2, 200),
            Value::tuple(vec![Value::Int(1), Value::Bool(true)]),
            Value::Record(Arc::new(vec![(1, Value::Int(5)), (4, Value::list(vec![]))])),
            Value::set([Value::Int(3), Value::Int(-40), Value::Sym(1)]),
            Value::list(vec![Value::Int(2), Value::Int(2)]),
            Value::map([
                (Value::Int(1), Value::set([])),
                (Value::Actor(0, 1), Value::Int(1000)),
            ]),
        ]
    }

    #[test]
    fn values_survive_encoding() {
        let s = sample();
        let mut bytes = Vec::new();
        encode(&s, &mut bytes);
        assert_eq!(decode(&bytes, s.len()), s);
        // Small numbers take one byte, booleans and `none` too.
        let mut b = Vec::new();
        encode(&[Value::Int(0), Value::Bool(true), Value::None], &mut b);
        assert_eq!(b.len(), 3);
        let mut b = Vec::new();
        encode(&[Value::Int(SMALL_MAX + 1)], &mut b);
        assert_eq!(b.len(), 3);
    }

    #[test]
    fn a_next_state_encodes_as_if_from_scratch() {
        let s = sample();
        let sb = SlotBytes::new(&s);
        // Unchanged (shared) slots, changed slots, and equal but unshared ones.
        let mut next = s.clone();
        next[3] = Value::Int(5);
        next[0] = Value::Bool(true);
        next[15] = Value::set([Value::Int(3), Value::Int(-40), Value::Sym(1)]);
        next[16] = Value::list(vec![Value::Int(1)]);
        next[11] = Value::Variant(8, Arc::new(vec![]));
        next[12] = Value::Int(3);
        let mut a = Vec::new();
        sb.encode_next(&next, &mut a);
        let mut b = Vec::new();
        encode(&next, &mut b);
        assert_eq!(a, b);
        let mut c = Vec::new();
        sb.encode_next(&s, &mut c);
        let mut d = Vec::new();
        encode(&s, &mut d);
        assert_eq!(c, d);
        // Every kind is cheaply equal to itself when shared.
        for v in &s {
            assert!(same(v, &v.clone()));
        }
        assert!(!same(&Value::Int(1), &Value::Int(2)));
        assert!(!same(&Value::list(vec![]), &Value::list(vec![])));
        assert!(!same(&Value::list(vec![]), &Value::tuple(vec![])));
        let r = Arc::new(vec![Value::None]);
        assert!(!same(&Value::Variant(1, r.clone()), &Value::Variant(2, r)));
    }

    #[test]
    fn different_states_encode_and_hash_differently() {
        let s = sample();
        let mut all = Vec::new();
        for i in 0..s.len() {
            for j in 0..s.len() {
                let mut b = Vec::new();
                encode(&[s[i].clone(), s[j].clone()], &mut b);
                all.push(b);
            }
        }
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
        let mut hashes: Vec<u64> = all.iter().map(|b| hash(b)).collect();
        hashes.sort();
        hashes.dedup();
        assert_eq!(hashes.len(), n);
    }

    #[test]
    fn every_byte_of_long_and_short_inputs_counts() {
        for len in [0usize, 1, 7, 8, 9, 31, 32, 33, 64, 100] {
            let base: Vec<u8> = (0..len as u8).collect();
            let h = hash(&base);
            for i in 0..len {
                let mut b = base.clone();
                b[i] ^= 1;
                assert_ne!(hash(&b), h, "byte {i} of {len}");
            }
            let mut longer = base.clone();
            longer.push(0);
            assert_ne!(hash(&longer), h);
        }
    }

    #[test]
    fn the_store_numbers_states_in_order_and_finds_them_again() {
        let mut st = StateStore::new(1);
        assert!(st.is_empty());
        let mut ids = Vec::new();
        for i in 0..5000i64 {
            let mut b = Vec::new();
            encode(&[Value::Int(i * 7)], &mut b);
            let (id, new) = st.insert(&b, hash(&b));
            assert!(new);
            ids.push(id);
        }
        assert_eq!(ids, (0..5000).collect::<Vec<u32>>());
        for i in 0..5000i64 {
            let mut b = Vec::new();
            encode(&[Value::Int(i * 7)], &mut b);
            assert_eq!(st.insert(&b, hash(&b)), (i as u32, false));
            assert_eq!(st.find(&b, hash(&b)), Some(i as u32));
            assert_eq!(&*st.get(i as u32), &[Value::Int(i * 7)]);
        }
        let mut b = Vec::new();
        encode(&[Value::Int(1)], &mut b);
        assert_eq!(st.find(&b, hash(&b)), None);
        assert_eq!(st.len(), 5000);
        assert!(st.memory() > 5000 * 8);
    }

    #[test]
    fn equal_hashes_are_told_apart_by_the_bytes() {
        let mut st = StateStore::new(1);
        let (a, b) = (vec![FALSE], vec![TRUE]);
        // The same hash for both: the table must compare the bytes.
        assert_eq!(st.insert(&a, 42), (0, true));
        assert_eq!(st.insert(&b, 42), (1, true));
        assert_eq!(st.insert(&b, 42), (1, false));
        assert_eq!(st.find(&a, 42), Some(0));
    }

    #[test]
    fn a_state_larger_than_a_segment_gets_its_own() {
        let mut st = StateStore::new(1);
        let big = Value::list(
            (0..(SEGMENT as i64 / 2))
                .map(|_| Value::Int(1000))
                .collect(),
        );
        let mut b = Vec::new();
        encode(&[big.clone()], &mut b);
        assert!(b.len() > SEGMENT);
        let mut small = Vec::new();
        encode(&[Value::Int(1)], &mut small);
        st.insert(&small, hash(&small));
        let (id, _) = st.insert(&b, hash(&b));
        assert_eq!(st.bytes(id), &b[..]);
        st.insert(&small, 3);
        let (id2, new) = st.insert(&[TRUE], 5);
        assert!(new);
        assert_eq!(st.bytes(id2), &[TRUE]);
    }
}
