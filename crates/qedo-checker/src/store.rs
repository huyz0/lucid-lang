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
//! when a state is encoded, which happens on the worker threads. The table
//! is split by hash into `SHARDS` independent tables, so a batch of new
//! states can be numbered by many threads at once ([`StateStore::insert_batch`]).

use crate::checkpoint::{bad, In, Out};
use crate::column::Column;
use crate::sorted::{SortedMap as BTreeMap, SortedSet as BTreeSet};
use crate::value::Value;
use std::path::Path;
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

/// The order in which a state's slots are encoded. Slots left out of state
/// identity (`ignore x`) come last, so a state's identity is a prefix of its
/// encoding (its *view*).
#[derive(Clone, Debug)]
pub struct Layout {
    order: Vec<usize>,
    /// The first `view` slots of `order` make up the identity.
    view: usize,
    /// The position of each slot in `order`.
    pos: Vec<u32>,
}

impl Layout {
    /// A layout for states of `slots` slots, without the `ignored` ones in
    /// their identity.
    pub fn new(slots: usize, ignored: &[u32]) -> Layout {
        let skip = |i: &usize| ignored.contains(&(*i as u32));
        let mut order: Vec<usize> = (0..slots).filter(|i| !skip(i)).collect();
        let view = order.len();
        order.extend((0..slots).filter(skip));
        let mut pos = vec![0; slots];
        for (k, &i) in order.iter().enumerate() {
            pos[i] = k as u32;
        }
        Layout { order, view, pos }
    }

    pub fn slots(&self) -> usize {
        self.order.len()
    }

    /// Whether every slot is part of the identity.
    pub fn whole(&self) -> bool {
        self.view == self.order.len()
    }
}

/// Appends the encoding of a state to `out`, and returns the length of its
/// view (the whole encoding unless some slots are ignored). Equal states have
/// equal encodings and different states different ones, because sets, maps
/// and records keep their elements in a fixed order.
pub fn encode(state: &[Value], layout: &Layout, out: &mut Vec<u8>) -> usize {
    let start = out.len();
    let mut view = 0;
    for (k, &i) in layout.order.iter().enumerate() {
        if k == layout.view {
            view = out.len() - start;
        }
        put_value(out, &state[i]);
    }
    if layout.whole() {
        view = out.len() - start;
    }
    view
}

/// The encoding of a state, slot by slot, so that the states after a step,
/// which share most slots with the state before, are encoded by copying the
/// unchanged slots' bytes.
pub struct SlotBytes<'a> {
    state: &'a [Value],
    layout: &'a Layout,
    bytes: &'a [u8],
    /// `bytes[ends[k - 1]..ends[k]]` encodes the `k`th slot of the layout.
    ends: &'a [usize],
}

impl<'a> SlotBytes<'a> {
    /// The encoding `bytes` of `state`, with the ends of its slots (as
    /// [`decode_into`] or [`encode_slots`] give them).
    pub fn new(
        state: &'a [Value],
        layout: &'a Layout,
        bytes: &'a [u8],
        ends: &'a [usize],
    ) -> SlotBytes<'a> {
        debug_assert_eq!(ends.len(), layout.slots());
        SlotBytes {
            state,
            layout,
            bytes,
            ends,
        }
    }

    /// Appends the encoding of `next` (a state with the same slots) to `out`
    /// and returns the length of its view, as [`encode`] does.
    pub fn encode_next(&self, next: &[Value], out: &mut Vec<u8>) -> usize {
        let begin = out.len();
        let mut view = 0;
        let mut start = 0;
        for (k, &i) in self.layout.order.iter().enumerate() {
            if k == self.layout.view {
                view = out.len() - begin;
            }
            let end = self.ends[k];
            if same(&self.state[i], &next[i]) {
                out.extend_from_slice(&self.bytes[start..end]);
            } else {
                put_value(out, &next[i]);
            }
            start = end;
        }
        if self.layout.whole() {
            view = out.len() - begin;
        }
        view
    }
}

impl SlotBytes<'_> {
    /// Appends the encoding of the state with `changes` (slots and their new
    /// values, each slot once) made to this one to `out`, and returns the
    /// length of its view, as [`encode`] does. Unchanged slots are copied
    /// in runs. Sorts `changes` into encoding order.
    pub fn encode_changes(&self, changes: &mut [(u32, Value)], out: &mut Vec<u8>) -> usize {
        let pos = &self.layout.pos;
        changes.sort_unstable_by_key(|(s, _)| pos[*s as usize]);
        let begin = out.len();
        let n = self.ends.len();
        // Where slot `k`'s bytes start in the parent's encoding.
        let start = |k: usize| if k == 0 { 0 } else { self.ends[k - 1] };
        let mut cursor = 0;
        let mut view = None;
        for (slot, v) in changes.iter() {
            let k = pos[*slot as usize] as usize;
            if view.is_none() && k >= self.layout.view {
                let to = start(self.layout.view);
                out.extend_from_slice(&self.bytes[cursor..to]);
                cursor = to;
                view = Some(out.len() - begin);
            }
            out.extend_from_slice(&self.bytes[cursor..start(k)]);
            put_value(out, v);
            cursor = self.ends[k];
        }
        if view.is_none() {
            let to = start(self.layout.view);
            out.extend_from_slice(&self.bytes[cursor..to]);
            cursor = to;
            view = Some(out.len() - begin);
        }
        out.extend_from_slice(&self.bytes[cursor..start(n)]);
        view.expect("the view ends somewhere")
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
            SET => Value::Set(Arc::new(BTreeSet::from_sorted(self.many()))),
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
                Value::Map(Arc::new(BTreeMap::from_sorted(v)))
            }
            small => Value::Int((small - SMALL) as i64 - SMALL_ZERO),
        }
    }
}

/// [`encode`], also pushing to `ends` where each slot's bytes end (in
/// layout order, counted from the start of this state's encoding).
pub fn encode_slots(
    state: &[Value],
    layout: &Layout,
    out: &mut Vec<u8>,
    ends: &mut Vec<usize>,
) -> usize {
    let start = out.len();
    let mut view = 0;
    for (k, &i) in layout.order.iter().enumerate() {
        if k == layout.view {
            view = out.len() - start;
        }
        put_value(out, &state[i]);
        ends.push(out.len() - start);
    }
    if layout.whole() {
        view = out.len() - start;
    }
    view
}

/// Decodes a state encoded with `layout` into `out` (which is empty), and
/// pushes to `ends` where each slot's bytes end, as [`encode_slots`] does.
pub fn decode_into(bytes: &[u8], layout: &Layout, out: &mut Vec<Value>, ends: &mut Vec<usize>) {
    let mut r = Reader { bytes, pos: 0 };
    if layout.whole() {
        out.reserve(layout.slots());
        for _ in 0..layout.slots() {
            out.push(r.value());
            ends.push(r.pos);
        }
        return;
    }
    out.resize(layout.slots(), Value::None);
    for &i in &layout.order {
        out[i] = r.value();
        ends.push(r.pos);
    }
}

/// Update a decoded state and its slot ends for the next state in a run.
/// Each encoding is self-delimiting, so a match of all the old slot's bytes
/// proves both equality and the new boundary, even after a length change.
pub(crate) fn decode_next(
    previous: &[u8],
    bytes: &[u8],
    layout: &Layout,
    out: &mut [Value],
    ends: &mut [usize],
) {
    debug_assert_eq!(ends.len(), layout.slots());
    debug_assert_eq!(out.len(), layout.slots());
    let mut r = Reader { bytes, pos: 0 };
    let mut start = 0;
    for (&slot, end) in layout.order.iter().zip(ends) {
        let old = &previous[start..*end];
        start = *end;
        // Small integers, booleans and None fit in just the tag byte.
        if old[0] == bytes[r.pos] && (old.len() == 1 || bytes[r.pos + 1..].starts_with(&old[1..])) {
            r.pos += old.len();
        } else {
            out[slot] = r.value();
        }
        *end = r.pos;
    }
    debug_assert_eq!(r.pos, bytes.len());
}

/// Decodes a state encoded with `layout`.
pub fn decode(bytes: &[u8], layout: &Layout) -> Vec<Value> {
    let mut r = Reader { bytes, pos: 0 };
    if layout.whole() {
        let mut out = Vec::with_capacity(layout.slots());
        for _ in 0..layout.slots() {
            out.push(r.value());
        }
        return out;
    }
    let mut out = vec![Value::None; layout.slots()];
    for &i in &layout.order {
        out[i] = r.value();
    }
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

/// Equal-length state views that reach this check already have matching
/// hash tags. Compare both ends together so LLVM can use 16-byte vectors.
/// The first and last windows may overlap, but never read past either slice.
#[inline]
fn equal_view(a: &[u8], b: &[u8]) -> bool {
    let n = a.len();
    if n != b.len() {
        return false;
    }
    if !(16..=64).contains(&n) {
        return a == b;
    }
    let mut diff = [0u8; 16];
    for i in 0..16 {
        diff[i] = (a[i] ^ b[i]) | (a[n - 16 + i] ^ b[n - 16 + i]);
    }
    // The outer two windows cover the entire 16..=32 byte case.
    if (33..=64).contains(&n) {
        for i in 0..16 {
            diff[i] |= (a[16 + i] ^ b[16 + i]) | (a[n - 32 + i] ^ b[n - 32 + i]);
        }
    }
    diff == [0; 16]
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
    fn new(entries: usize) -> Table {
        Table {
            entries: vec![0; entries],
            len: 0,
        }
    }

    /// Grows the table now, if need be, so `more` entries can be put
    /// without it growing (and moving entries).
    fn reserve(&mut self, more: usize) {
        while (self.len + more) * 4 >= self.entries.len() * 3 {
            self.grow();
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
        self.entries[pos] = entry(h, id);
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

    /// Asks the processor to start loading the entry where a state with
    /// hash `h` would be, so a later lookup does not wait for memory (the
    /// table is far larger than the caches).
    #[inline]
    fn prefetch(&self, h: u64) {
        #[cfg(target_arch = "x86_64")]
        {
            let pos = (h >> 32) as usize & self.mask();
            // SAFETY: `pos` is masked to the table's length, so the address
            // is inside the table; a prefetch reads nothing and cannot fault.
            unsafe {
                use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
                _mm_prefetch::<_MM_HINT_T0>(self.entries.as_ptr().add(pos) as *const i8);
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        let _ = h;
    }
}

/// The table entry for a state with hash `h` and number `id`.
#[inline]
fn entry(h: u64, id: u32) -> u64 {
    (h & !0xFFFF_FFFF) + (id as u64 + 1)
}

/// The number of independent tables, picked by the low bits of the hash
/// (the table itself uses the high half).
const SHARDS: usize = 64;

#[inline]
fn shard(h: u64) -> usize {
    h as usize & (SHARDS - 1)
}

/// A state to add with [`StateStore::insert_batch`]: its encoding, the
/// length of its view and the hash of its view.
pub type Candidate<'a> = (&'a [u8], usize, u64);

/// Reused across BFS batches, released before graph analysis. Candidate
/// index, matching state (MAX for new), and provisional table position.
#[derive(Default)]
pub(crate) struct BatchScratch(Vec<(u32, u32, usize)>);

#[cfg(test)]
impl BatchScratch {
    pub(crate) fn capacity(&self) -> usize {
        self.0.capacity()
    }
}

/// Segments hold up to 64 MiB of encoded states (4 KiB in unit tests, to
/// test filling them); a state never spans two.
const SEGMENT: usize = if cfg!(test) { 1 << 12 } else { 1 << 26 };
/// The size of the first segment (1 KiB in unit tests).
const FIRST_SEGMENT: usize = if cfg!(test) { 1 << 10 } else { 1 << 16 };

/// A segment of encoded states: in memory, or written to the spill file and
/// mapped back (see [`crate::disk`]).
enum Seg {
    Mem(Vec<u8>),
    #[cfg(unix)]
    Disk {
        map: crate::disk::Mapped,
        /// Where it is in the file, and the hash of its bytes.
        at: u64,
        sum: u64,
    },
}

impl Seg {
    #[inline]
    fn bytes(&self) -> &[u8] {
        match self {
            Seg::Mem(v) => v,
            #[cfg(unix)]
            Seg::Disk { map, .. } => map.bytes(),
        }
    }

    /// Bytes reserved for it.
    fn size(&self) -> usize {
        match self {
            Seg::Mem(v) => v.capacity(),
            #[cfg(unix)]
            Seg::Disk { map, .. } => map.bytes().len(),
        }
    }

    /// Bytes of memory it holds (a mapped segment is paged by the system).
    fn memory(&self) -> usize {
        match self {
            Seg::Mem(v) => v.capacity(),
            #[cfg(unix)]
            Seg::Disk { .. } => 0,
        }
    }
}

/// The files of a store on disk: the encoded states, where each starts in its
/// segment, and the length of each view.
#[cfg(unix)]
const STATES: &str = "states.bin";
const STARTS: &str = "starts.bin";
pub(crate) const VIEWS: &str = "views.bin";

/// Every explored state, numbered in the order they were added.
pub struct StateStore {
    layout: Layout,
    segments: Vec<Seg>,
    /// Per segment: its first state.
    firsts: Vec<u32>,
    /// Per state: where it starts in its segment. It ends where the next
    /// state starts, or with the segment.
    starts: Column<u32>,
    /// Per state, when some slots are ignored: the length of its view.
    views: Column<u32>,
    tables: Vec<Table>,
    /// Where full segments go, when states are kept on disk.
    #[cfg(unix)]
    spill: Option<crate::disk::Spill>,
    /// Why states stopped going to disk, if writing failed.
    disk_error: Option<String>,
}

impl StateStore {
    /// An empty store for states encoded with `layout`.
    pub fn new(layout: Layout) -> StateStore {
        StateStore {
            layout,
            segments: vec![],
            firsts: vec![],
            starts: Column::default(),
            views: Column::default(),
            tables: (0..SHARDS).map(|_| Table::new(256)).collect(),
            #[cfg(unix)]
            spill: None,
            disk_error: None,
        }
    }

    /// From now on, keeps states in files in `dir`.
    #[cfg(unix)]
    pub fn store_in(&mut self, dir: &Path) -> std::io::Result<()> {
        self.spill = Some(crate::disk::Spill::open(&dir.join(STATES), 0)?);
        self.starts.store_in(&dir.join(STARTS))?;
        if !self.layout.whole() {
            self.views.store_in(&dir.join(VIEWS))?;
        }
        Ok(())
    }

    /// Moves what the store knows about each state to disk, if it is to live
    /// there and there is enough of it.
    #[cfg(unix)]
    pub fn settle(&mut self) {
        for r in [self.starts.settle(), self.views.settle()] {
            self.disk_result(r);
        }
    }

    /// Remembers the first error of writing to disk.
    #[cfg(unix)]
    pub fn disk_result(&mut self, r: std::io::Result<()>) {
        if let Err(e) = r {
            self.disk_error.get_or_insert(e.to_string());
        }
    }

    /// Why states stopped going to disk, if writing them failed (they are
    /// then kept in memory).
    pub fn disk_error(&self) -> Option<&str> {
        self.disk_error.as_deref()
    }

    /// Writes the last segment, if in memory and states go to disk.
    #[cfg(unix)]
    fn seal(&mut self) {
        let (Some(spill), Some(Seg::Mem(v))) = (&mut self.spill, self.segments.last()) else {
            return;
        };
        if spill.broken {
            return;
        }
        match spill.put(v) {
            Ok((at, map)) => {
                let sum = hash(v);
                *self.segments.last_mut().expect("a last segment") = Seg::Disk { map, at, sum };
                // Older states are looked at less and less.
                for seg in &self.segments {
                    if let Seg::Disk { map, .. } = seg {
                        map.release();
                    }
                }
            }
            Err(e) => {
                spill.give_up();
                self.disk_result(Err(e));
            }
        }
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn len(&self) -> usize {
        self.starts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }

    /// The encoding of state `i`.
    #[inline]
    pub fn bytes(&self, i: u32) -> &[u8] {
        let seg = self.firsts.partition_point(|&first| first <= i) - 1;
        let bytes = self.segments[seg].bytes();
        let start = self.starts[i as usize] as usize;
        if self.firsts.get(seg + 1) == Some(&(i + 1)) {
            return &bytes[start..];
        }
        match self.starts.get(i as usize + 1) {
            Some(end) => &bytes[start..end as usize],
            None => &bytes[start..],
        }
    }

    /// State `i`, decoded.
    pub fn get(&self, i: u32) -> Arc<[Value]> {
        decode(self.bytes(i), &self.layout).into()
    }

    /// The identity part of state `i`'s encoding.
    fn view(&self, i: u32) -> &[u8] {
        let b = self.bytes(i);
        match self.views.get(i as usize) {
            Some(v) => &b[..v as usize],
            None => b,
        }
    }

    /// The number of the state encoded as `bytes` (whose view is
    /// `bytes[..view]`, with hash `h`), if a state with that view is stored.
    /// Only reads, so workers can look states up while none is added.
    pub fn find(&self, bytes: &[u8], view: usize, h: u64) -> Option<u32> {
        self.tables[shard(h)]
            .find(h, |id| equal_view(self.view(id), &bytes[..view]))
            .ok()
    }

    /// Starts loading the table entry where a state with hash `h` would
    /// be, ahead of a [`StateStore::insert`].
    #[inline]
    pub fn prefetch(&self, h: u64) {
        self.tables[shard(h)].prefetch(h);
    }

    /// The number of the state encoded as `bytes` (whose view is
    /// `bytes[..view]`, with hash `h` of the view), and whether it was added
    /// now. A state whose view is stored already is that state.
    pub fn insert(&mut self, bytes: &[u8], view: usize, h: u64) -> (u32, bool) {
        let s = shard(h);
        let pos = match self.tables[s].find(h, |id| equal_view(self.view(id), &bytes[..view])) {
            Ok(id) => return (id, false),
            Err(pos) => pos,
        };
        let id = self.push(bytes, view);
        self.tables[s].put(pos, h, id);
        (id, true)
    }

    /// The capacity of a new segment for a state of `len` bytes: as much as
    /// all segments so far (at least `FIRST_SEGMENT`), up to `SEGMENT`, so
    /// small models reserve little memory; a state that does not fit gets
    /// its own.
    fn segment_size(&self, len: usize) -> usize {
        let stored: usize = self.segments.iter().map(Seg::size).sum();
        SEGMENT.min(stored.max(FIRST_SEGMENT)).max(len)
    }

    /// Adds the encoding of a state to the end, without indexing it.
    fn push(&mut self, bytes: &[u8], view: usize) -> u32 {
        let id = self.starts.len() as u32;
        let fits = matches!(self.segments.last(),
            Some(Seg::Mem(s)) if s.capacity() - s.len() >= bytes.len());
        if !fits {
            #[cfg(unix)]
            self.seal();
            let v = Vec::with_capacity(self.segment_size(bytes.len()));
            self.segments.push(Seg::Mem(v));
            self.firsts.push(id);
        }
        let Some(Seg::Mem(buf)) = self.segments.last_mut() else {
            unreachable!("the last segment is in memory");
        };
        self.starts.push(buf.len() as u32);
        buf.extend_from_slice(bytes);
        if !self.layout.whole() {
            self.views.push(view as u32);
        }
        id
    }

    /// [`StateStore::insert`] for each candidate in turn, with the same
    /// numbers and answers, but with the table work spread over `workers`
    /// threads: each shard of the table is handled by one thread.
    ///
    /// While a shard is filled, a new candidate is entered under a
    /// provisional number (its own index past the stored states), so later
    /// copies of it in the batch find it. Then the new states are numbered
    /// in candidate order and the provisional entries are rewritten.
    pub fn insert_batch(&mut self, cands: &[Candidate], workers: usize) -> Vec<(u32, bool)> {
        self.insert_batch_with(
            cands,
            &mut crate::workers::Workers::new(workers),
            &mut BatchScratch::default(),
        )
    }

    pub(crate) fn insert_batch_with(
        &mut self,
        cands: &[Candidate],
        workers: &mut crate::workers::Workers,
        scratch: &mut BatchScratch,
    ) -> Vec<(u32, bool)> {
        let base = self.starts.len();
        assert!(
            base + cands.len() < u32::MAX as usize,
            "too many states to number"
        );
        // The candidates of each shard, in order: by_shard(s).
        let mut ends = [0usize; SHARDS];
        for &(_, _, h) in cands {
            ends[shard(h)] += 1;
        }
        for s in 1..SHARDS {
            ends[s] += ends[s - 1];
        }
        // Overwrite the active prefix. Only new states need a table position.
        scratch
            .0
            .resize(cands.len().max(scratch.0.len()), (0, 0, 0));
        let found = &mut scratch.0[..cands.len()];
        let mut fill = ends;
        for (c, &(_, _, h)) in cands.iter().enumerate().rev() {
            let s = shard(h);
            fill[s] -= 1;
            found[fill[s]].0 = c as u32;
        }
        let mut tables = std::mem::take(&mut self.tables);
        let mut remaining = &mut *found;
        let mut jobs = Vec::with_capacity(SHARDS);
        for (s, t) in tables.iter_mut().enumerate() {
            let (mine, rest) = remaining.split_at_mut(ends[s] - fill[s]);
            jobs.push((t, mine));
            remaining = rest;
        }
        let this = &*self;
        workers.for_each_mut(&mut jobs, |_, (t, mine)| {
            t.reserve(mine.len());
            // How many candidates ahead to start loading entries.
            const AHEAD: usize = 8;
            for &(c, _, _) in mine.iter().take(AHEAD) {
                t.prefetch(cands[c as usize].2);
            }
            for k in 0..mine.len() {
                if let Some(&(next, _, _)) = mine[k..].get(AHEAD) {
                    t.prefetch(cands[next as usize].2);
                }
                let (c, id, slot) = &mut mine[k];
                let (bytes, view, h) = cands[*c as usize];
                let same = |id: u32| match (id as usize).checked_sub(base) {
                    None => equal_view(this.view(id), &bytes[..view]),
                    Some(k) => {
                        let (b, v, _) = cands[k];
                        equal_view(&b[..v], &bytes[..view])
                    }
                };
                match t.find(h, same) {
                    Ok(existing) => *id = existing,
                    Err(pos) => {
                        t.put(pos, h, (base + *c as usize) as u32);
                        *id = u32::MAX;
                        *slot = pos;
                    }
                }
            }
        });
        // Rank each first occurrence by its position in candidate order.
        // Each group of 64 candidates shares a mask and the ID of its
        // first new state. The number of lower set bits gives a new state's
        // offset within the group. Duplicates use the original's position.
        let mut ranks = vec![(0u64, 0u32); cands.len().div_ceil(64)];
        for (_, records) in jobs.iter() {
            for &(c, id, _) in records.iter() {
                if id == u32::MAX {
                    ranks[c as usize / 64].0 |= 1u64 << (c % 64);
                }
            }
        }
        let mut next = base as u32;
        for (mask, offset) in &mut ranks {
            *offset = next;
            next += mask.count_ones();
        }
        // Shards can now translate provisional IDs independently while the
        // caller appends bytes in order. Only the caller touches segments, so
        // segment boundaries and disk checkpoints match serial insertion.
        workers.for_each_with(
            &mut jobs,
            // Fixups are short. Limit wakeups while the caller copies bytes.
            cands.len().div_ceil(24576).min(4),
            |_, (t, records)| {
                for (c, id, pos) in records.iter_mut() {
                    let first = *id == u32::MAX;
                    let original = if first {
                        *c
                    } else if let Some(candidate) = id.checked_sub(base as u32) {
                        candidate
                    } else {
                        // Already stored before this batch, so its ID is final.
                        *pos = usize::MAX;
                        continue;
                    };
                    let (mask, offset) = ranks[original as usize / 64];
                    *id = offset + (mask & ((1u64 << (original % 64)) - 1)).count_ones();
                    if first {
                        t.entries[*pos] = entry(cands[*c as usize].2, *id);
                    } else {
                        *pos = usize::MAX;
                    }
                }
            },
            || {
                for (block, &(mut mask, offset)) in ranks.iter().enumerate() {
                    debug_assert_eq!(self.len(), offset as usize);
                    while mask != 0 {
                        let (bytes, view, _) = cands[block * 64 + mask.trailing_zeros() as usize];
                        self.push(bytes, view);
                        mask &= mask - 1;
                    }
                }
            },
        );
        drop(jobs);
        // Only newly inserted states retain a table position.
        let mut out = vec![(0, false); cands.len()];
        for &(c, id, pos) in found.iter() {
            out[c as usize] = (id, pos != usize::MAX);
        }
        self.tables = tables;
        out
    }

    /// Writes the store to a checkpoint: segments on disk by place (the
    /// spill file is flushed first), the rest in full; then where each state
    /// is. The table is not written: [`StateStore::load`] rebuilds it.
    pub fn save<W: std::io::Write>(&self, o: &mut Out<W>) -> std::io::Result<()> {
        #[cfg(unix)]
        match &self.spill {
            Some(spill) => {
                spill.sync()?;
                o.bool(true)?;
                o.u64(spill.end())?;
            }
            None => o.bool(false)?,
        }
        #[cfg(not(unix))]
        o.bool(false)?;
        o.len(self.segments.len())?;
        for seg in &self.segments {
            match seg {
                Seg::Mem(v) => {
                    o.u8(0)?;
                    o.len(v.capacity())?;
                    o.bytes(v)?;
                }
                #[cfg(unix)]
                Seg::Disk { map, at, sum } => {
                    o.u8(1)?;
                    o.u64(*at)?;
                    o.len(map.bytes().len())?;
                    o.u64(*sum)?;
                }
            }
        }
        o.u32s(&self.firsts)?;
        self.starts.save(o)?;
        self.views.save(o)
    }

    /// Reads a store written by [`StateStore::save`], with its files (if it
    /// had any) in `dir`.
    pub fn load<R: std::io::Read>(
        layout: Layout,
        i: &mut In<R>,
        dir: &Path,
    ) -> std::io::Result<StateStore> {
        let mut st = StateStore::new(layout);
        if i.bool()? {
            let end = i.u64()?;
            #[cfg(unix)]
            {
                st.spill = Some(crate::disk::Spill::open(&dir.join(STATES), end)?);
            }
            #[cfg(not(unix))]
            return Err(bad(&format!("states on disk, up to {end}")));
        }
        let n = i.len(u32::MAX as u64)?;
        for _ in 0..n {
            let seg = match i.u8()? {
                0 => {
                    let cap = i.len(u32::MAX as u64)?;
                    let bytes = i.bytes()?;
                    if bytes.len() > cap {
                        return Err(bad("segment"));
                    }
                    let mut v = Vec::with_capacity(cap);
                    v.extend_from_slice(&bytes);
                    Seg::Mem(v)
                }
                #[cfg(unix)]
                1 => {
                    let at = i.u64()?;
                    let len = i.len(u32::MAX as u64)?;
                    let sum = i.u64()?;
                    let spill = st.spill.as_ref().ok_or_else(|| bad("no state file"))?;
                    let map = spill.map(at, len)?;
                    if hash(map.bytes()) != sum {
                        return Err(bad("state file changed"));
                    }
                    Seg::Disk { map, at, sum }
                }
                _ => return Err(bad("segment kind")),
            };
            st.segments.push(seg);
        }
        st.firsts = i.u32s()?;
        st.starts = Column::load(i, &dir.join(STARTS))?;
        st.views = Column::load(i, &dir.join(VIEWS))?;
        let n = st.starts.len();
        let views = if st.layout.whole() { 0 } else { n };
        if st.views.len() != views {
            return Err(bad("views"));
        }
        // Every segment holds at least one state, and the states of a
        // segment follow each other to its end.
        if st.firsts.len() != st.segments.len() || st.segments.is_empty() != st.starts.is_empty() {
            return Err(bad("segments"));
        }
        for (k, seg) in st.segments.iter().enumerate() {
            let from = st.firsts[k] as usize;
            let to = st.firsts.get(k + 1).map_or(n, |&next| next as usize);
            if (k == 0 && from != 0) || from >= to || to > n {
                return Err(bad("segments"));
            }
            let ends = (from + 1..to).map(|id| st.starts[id]);
            let ends = ends.chain([seg.bytes().len() as u32]);
            for (id, end) in (from..to).zip(ends) {
                let start = st.starts[id];
                let fits = start <= end && st.views.get(id).is_none_or(|v| v <= end - start);
                if !fits {
                    return Err(bad("state"));
                }
            }
        }
        // Rebuild the table, in order, so lookups find the same numbers.
        for k in 0..n as u32 {
            let h = hash(st.view(k));
            let t = &mut st.tables[shard(h)];
            let pos = t.find(h, |_| false).expect_err("nothing is the same");
            t.put(pos, h, k);
        }
        Ok(st)
    }

    /// Memory held, in bytes (for statistics).
    pub fn memory(&self) -> usize {
        self.segments.iter().map(Seg::memory).sum::<usize>()
            + self.firsts.capacity() * 4
            + self.starts.memory()
            + self.views.memory()
            + self.tables.iter().map(Table::bytes).sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lay(n: usize) -> Layout {
        Layout::new(n, &[])
    }

    /// Every way of changing a few slots of `sample()`, encoded from the
    /// parent's bytes, gives the encoding of the changed state.
    #[test]
    fn changes_encode_like_whole_states() {
        let s = sample();
        let n = s.len();
        let layouts = [
            lay(n),
            Layout::new(n, &[0]),
            Layout::new(n, &[3, 9]),
            Layout::new(n, &[(n - 1) as u32]),
            Layout::new(n, &(0..n as u32).collect::<Vec<_>>()),
        ];
        let news = [
            Value::Int(1000),
            Value::Bool(true),
            Value::list(vec![Value::None]),
        ];
        let picks: [&[usize]; 8] = [
            &[],
            &[0],
            &[n - 1],
            &[5, 2],
            &[9, 3, 0],
            &[n - 1, 0, 8],
            &[1, 2, 3, 4],
            &[10, 15, 16, 17, 11],
        ];
        for l in &layouts {
            let (mut pb, mut pe) = (Vec::new(), Vec::new());
            let pv = encode_slots(&s, l, &mut pb, &mut pe);
            assert_eq!((pv, pe.len()), (encode(&s, l, &mut Vec::new()), n));
            let parent = SlotBytes::new(&s, l, &pb, &pe);
            for pick in picks {
                let mut changes: Vec<(u32, Value)> = pick
                    .iter()
                    .enumerate()
                    .map(|(k, &i)| (i as u32, news[k % news.len()].clone()))
                    .collect();
                let mut next = s.clone();
                for (i, v) in &changes {
                    next[*i as usize] = v.clone();
                }
                let mut want = vec![7u8];
                let view = encode(&next, l, &mut want);
                let mut got = vec![7u8];
                assert_eq!(
                    parent.encode_changes(&mut changes, &mut got),
                    view,
                    "{pick:?}"
                );
                assert_eq!(got, want, "{pick:?}");
            }
        }
    }

    #[test]
    fn decoding_gives_slot_ends() {
        let s = sample();
        for l in [lay(s.len()), Layout::new(s.len(), &[2, 4])] {
            let (mut bytes, mut ends) = (Vec::new(), Vec::new());
            encode_slots(&s, &l, &mut bytes, &mut ends);
            let (mut out, mut ends2) = (Vec::new(), Vec::new());
            decode_into(&bytes, &l, &mut out, &mut ends2);
            assert_eq!((out, ends2), (s.clone(), ends.clone()));
            // Ends and views count from the start of this state's bytes.
            let (mut after, mut ends3) = (vec![9, 9, 9], Vec::new());
            let view = encode_slots(&s, &l, &mut after, &mut ends3);
            assert_eq!(view, encode(&s, &l, &mut Vec::new()));
            assert_eq!((&after[3..], ends3), (&bytes[..], ends));
        }
    }

    /// For stores that have no files.
    const NO_FILES: &str = "/no/such/directory";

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
    fn incremental_decode_tracks_moving_slot_boundaries() {
        let mut state = sample();
        let n = state.len();
        for layout in [lay(n), Layout::new(n, &[1, 11, 16])] {
            let (mut previous, mut ends, mut out) = (Vec::new(), Vec::new(), Vec::new());
            encode(&state, &layout, &mut previous);
            decode_into(&previous, &layout, &mut out, &mut ends);
            // Grow and shrink slots, including changes with the same tag and
            // length, while the last map remains shared across all updates.
            let last = out[n - 1].clone();
            for (i, value) in [
                (0, Value::Int(i64::MIN)),
                (16, Value::list(vec![Value::Int(2), Value::Int(3)])),
                (16, Value::list(vec![])),
                (11, Value::Variant(7, Arc::new(vec![Value::Int(1)]))),
                (0, Value::Bool(false)),
                (1, Value::Bool(false)),
            ] {
                state[i] = value;
                let (mut bytes, mut expected) = (Vec::new(), Vec::new());
                encode_slots(&state, &layout, &mut bytes, &mut expected);
                decode_next(&previous, &bytes, &layout, &mut out, &mut ends);
                assert_eq!(out, state);
                assert_eq!(ends, expected);
                assert!(same(&last, &out[n - 1]));
                previous = bytes;
            }
            state = sample();
        }
    }

    #[test]
    fn values_survive_encoding() {
        let s = sample();
        let mut bytes = Vec::new();
        encode(&s, &lay(s.len()), &mut bytes);
        assert_eq!(decode(&bytes, &lay(s.len())), s);
        // Small numbers take one byte, booleans and `none` too.
        let mut b = Vec::new();
        encode(
            &[Value::Int(0), Value::Bool(true), Value::None],
            &lay(3),
            &mut b,
        );
        assert_eq!(b.len(), 3);
        let mut b = Vec::new();
        encode(&[Value::Int(SMALL_MAX + 1)], &lay(1), &mut b);
        assert_eq!(b.len(), 3);
    }

    #[test]
    fn a_next_state_encodes_as_if_from_scratch() {
        let s = sample();
        let l = lay(s.len());
        let (mut pb, mut pe) = (Vec::new(), Vec::new());
        encode_slots(&s, &l, &mut pb, &mut pe);
        let sb = SlotBytes::new(&s, &l, &pb, &pe);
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
        encode(&next, &lay(next.len()), &mut b);
        assert_eq!(a, b);
        let mut c = Vec::new();
        sb.encode_next(&s, &mut c);
        let mut d = Vec::new();
        encode(&s, &lay(s.len()), &mut d);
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
                encode(&[s[i].clone(), s[j].clone()], &lay(2), &mut b);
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
        let mut st = StateStore::new(lay(1));
        assert!(st.is_empty());
        let mut ids = Vec::new();
        for i in 0..5000i64 {
            let mut b = Vec::new();
            encode(&[Value::Int(i * 7)], &lay(1), &mut b);
            let (id, new) = st.insert(&b, b.len(), hash(&b));
            assert!(new);
            ids.push(id);
        }
        assert_eq!(ids, (0..5000).collect::<Vec<u32>>());
        for i in 0..5000i64 {
            let mut b = Vec::new();
            encode(&[Value::Int(i * 7)], &lay(1), &mut b);
            assert_eq!(st.insert(&b, b.len(), hash(&b)), (i as u32, false));
            assert_eq!(st.find(&b, b.len(), hash(&b)), Some(i as u32));
            assert_eq!(&*st.get(i as u32), &[Value::Int(i * 7)]);
        }
        let mut b = Vec::new();
        encode(&[Value::Int(1)], &lay(1), &mut b);
        assert_eq!(st.find(&b, b.len(), hash(&b)), None);
        assert_eq!(st.len(), 5000);
        assert!(st.memory() > 5000 * 8);
    }

    #[test]
    fn ignored_slots_are_kept_but_left_out_of_identity() {
        let l = Layout::new(3, &[1]);
        assert!(!l.whole());
        let a = [Value::Int(1), Value::Int(100), Value::Bool(true)];
        let b = [Value::Int(1), Value::Int(200), Value::Bool(true)];
        let c = [Value::Int(2), Value::Int(100), Value::Bool(true)];
        let mut st = StateStore::new(l.clone());
        for (s, id, new) in [(&a, 0, true), (&b, 0, false), (&c, 1, true)] {
            let mut bytes = Vec::new();
            let view = encode(s, &l, &mut bytes);
            assert_eq!(view, 2, "the view leaves out the ignored number");
            assert_eq!(st.insert(&bytes, view, hash(&bytes[..view])), (id, new));
            assert_eq!(st.find(&bytes, view, hash(&bytes[..view])), Some(id));
            // Incremental encoding gives the same bytes and view.
            let (mut pb, mut pe) = (Vec::new(), Vec::new());
            encode_slots(&a, &l, &mut pb, &mut pe);
            let parent = SlotBytes::new(&a, &l, &pb, &pe);
            let mut again = Vec::new();
            assert_eq!(parent.encode_next(s, &mut again), view);
            assert_eq!(again, bytes);
        }
        // The first state with a view is the one kept, ignored slot included.
        assert_eq!(&*st.get(0), &a[..]);
        assert_eq!(&*st.get(1), &c[..]);
        assert_eq!(decode(st.bytes(1), &l), c.to_vec());
        // Every slot ignored: the view is empty.
        let all = Layout::new(2, &[0, 1]);
        let mut bytes = Vec::new();
        assert_eq!(encode(&[Value::Int(1), Value::Int(2)], &all, &mut bytes), 0);
        assert_eq!(all.slots(), 2);
    }

    #[test]
    fn standalone_batch_returns_first_discoveries_and_repeats() {
        let mut store = StateStore::new(lay(1));
        let candidates: [Candidate; 3] = [(&[TRUE], 1, 42), (&[FALSE], 1, 42), (&[TRUE], 1, 42)];
        assert_eq!(
            store.insert_batch(&candidates, 2),
            [(0, true), (1, true), (0, false)]
        );
        assert_eq!(
            store.insert_batch(&candidates, 1),
            [(0, false), (1, false), (0, false)]
        );
    }

    #[test]
    fn equal_hashes_are_told_apart_by_the_bytes() {
        let mut st = StateStore::new(lay(1));
        let (a, b) = (vec![FALSE], vec![TRUE]);
        // The same hash for both: the table must compare the bytes.
        assert_eq!(st.insert(&a, a.len(), 42), (0, true));
        assert_eq!(st.insert(&b, b.len(), 42), (1, true));
        assert_eq!(st.insert(&b, b.len(), 42), (1, false));
        assert_eq!(st.find(&a, a.len(), 42), Some(0));
    }

    /// A batch is numbered exactly as inserting its states one by one,
    /// whatever the number of threads: states stored before, repeats
    /// within the batch, ignored slots, and hashes that collide (only the
    /// low bits, to pick the same shard, or all 64 bits).
    #[test]
    fn a_batch_is_numbered_like_single_inserts() {
        let layout = Layout::new(2, &[1]);
        let enc = |i: i64, j: i64| {
            let mut b = Vec::new();
            let view = encode(&[Value::Int(i), Value::Int(j)], &layout, &mut b);
            let h = match i % 5 {
                0 => 7,
                1 => hash(&b[..view]) & !63 | 9,
                _ => hash(&b[..view]),
            };
            (b, view, h)
        };
        // Repeats both of earlier states and within the batch; the second
        // slot is ignored, so (i, j) and (i, j + 1) are the same state.
        let before: Vec<_> = (0..300).map(|i| enc(i * 3, 0)).collect();
        let batch: Vec<_> = (0..2000).map(|k| enc((k * 7919) % 1500, k % 3)).collect();
        for workers in [1, 2, 5] {
            let mut one = StateStore::new(layout.clone());
            let mut many = StateStore::new(layout.clone());
            for (b, v, h) in &before {
                assert_eq!(one.insert(b, *v, *h), many.insert(b, *v, *h));
            }
            let want: Vec<_> = batch
                .iter()
                .map(|(b, v, h)| one.insert(b, *v, *h))
                .collect();
            let cands: Vec<Candidate> = batch.iter().map(|(b, v, h)| (&b[..], *v, *h)).collect();
            let mut pool = crate::workers::Workers::new(workers);
            let mut scratch = BatchScratch::default();
            assert_eq!(
                many.insert_batch_with(&cands, &mut pool, &mut scratch),
                want
            );
            // Reuse the same records for shorter and longer all-hit batches.
            // Stale provisional positions must never rewrite table entries.
            let capacity = scratch.0.capacity();
            for n in [13, 0, cands.len()] {
                let expected: Vec<_> = want[..n].iter().map(|&(id, _)| (id, false)).collect();
                assert_eq!(
                    many.insert_batch_with(&cands[..n], &mut pool, &mut scratch),
                    expected
                );
                assert_eq!(scratch.0.capacity(), capacity);
            }
            assert!(want.iter().any(|w| !w.1) && want.iter().any(|w| w.1));
            let used = many.tables.iter().filter(|t| t.len > 0).count();
            assert!(used > SHARDS / 2, "states spread over the shards: {used}");
            assert_eq!(many.len(), one.len());
            for i in 0..one.len() as u32 {
                assert_eq!(many.bytes(i), one.bytes(i));
            }
            // The table entries were rewritten to the final numbers.
            for (b, v, h) in before.iter().chain(&batch) {
                assert_eq!(many.find(b, *v, *h), one.find(b, *v, *h));
                assert_eq!(many.insert(b, *v, *h), one.insert(b, *v, *h));
            }
            let extra = enc(-1, 0);
            assert_eq!(
                many.insert(&extra.0, extra.1, extra.2),
                (one.len() as u32, true)
            );
            assert_eq!(many.insert_batch(&[], workers), vec![]);
        }
    }

    /// A store of `n` states with an ignored slot, then `more` added.
    fn filled(st: &mut StateStore, from: i64, to: i64) {
        for i in from..to {
            let mut b = Vec::new();
            let view = encode(&[Value::Int(i), Value::Int(-i)], st.layout(), &mut b);
            st.insert(&b, view, hash(&b[..view]));
        }
    }

    fn same_store(a: &StateStore, b: &StateStore) {
        assert_eq!(a.len(), b.len());
        for i in 0..a.len() as u32 {
            assert_eq!(a.bytes(i), b.bytes(i));
            let (bytes, view) = (a.bytes(i), a.view(i).len());
            let h = hash(&bytes[..view]);
            assert_eq!(b.find(bytes, view, h), Some(i));
        }
    }

    fn saved(st: &StateStore) -> Vec<u8> {
        let mut o = Out::new(Vec::new());
        st.save(&mut o).unwrap();
        o.finish().unwrap()
    }

    #[test]
    fn a_saved_store_loads_the_same() {
        for layout in [Layout::new(2, &[1]), lay(2)] {
            let mut st = StateStore::new(layout.clone());
            filled(&mut st, 0, 700);
            assert!(st.segments.len() > 2);
            let data = saved(&st);
            let mut back =
                StateStore::load(layout.clone(), &mut In(&data[..]), NO_FILES.as_ref()).unwrap();
            same_store(&st, &back);
            let sizes = |s: &StateStore| s.segments.iter().map(Seg::size).collect::<Vec<_>>();
            assert_eq!(sizes(&back), sizes(&st));
            // It carries on as the original does.
            filled(&mut st, 650, 800);
            filled(&mut back, 650, 800);
            same_store(&st, &back);
            // Cut short, it fails.
            for n in [0, 9, data.len() / 2, data.len() - 9] {
                assert!(
                    StateStore::load(layout.clone(), &mut In(&data[..n]), NO_FILES.as_ref())
                        .is_err()
                );
            }
        }
        let empty = StateStore::new(lay(1));
        let back =
            StateStore::load(lay(1), &mut In(&saved(&empty)[..]), NO_FILES.as_ref()).unwrap();
        assert!(back.is_empty());
    }

    /// Changes an entry of a column in memory.
    fn set(c: &mut Column<u32>, i: usize, to: u32) {
        let mut all = std::mem::take(c).into_vec();
        all[i] = to;
        c.extend_from_slice(&all);
    }

    #[test]
    fn inconsistent_checkpoints_are_refused() {
        let layout = Layout::new(2, &[1]);
        let mut st = StateStore::new(layout.clone());
        filled(&mut st, 0, 10);
        let load = |st: &StateStore, layout: &Layout| {
            let data = saved(st);
            StateStore::load(layout.clone(), &mut In(&data[..]), NO_FILES.as_ref()).map(drop)
        };
        // Views missing, or present where nothing is ignored.
        assert!(load(&st, &lay(2)).is_err());
        let mut whole = StateStore::new(lay(2));
        filled(&mut whole, 0, 3);
        assert!(load(&whole, &layout).is_err());
        let mut bad = StateStore::new(layout.clone());
        filled(&mut bad, 0, 3);
        set(&mut bad.starts, 1, 5);
        assert!(load(&bad, &layout).is_err());
        set(&mut bad.starts, 1, 60_000);
        assert!(load(&bad, &layout).is_err());
        set(&mut bad.starts, 1, 2);
        assert!(load(&bad, &layout).is_ok());
        // Segments that do not divide the states between them.
        let mut two = StateStore::new(layout.clone());
        filled(&mut two, 0, 700);
        assert!(two.firsts.len() > 2 && load(&two, &layout).is_ok());
        let firsts = two.firsts.clone();
        for (k, first) in [(0, 1), (1, 0), (2, firsts[1]), (2, 701)] {
            two.firsts = firsts.clone();
            two.firsts[k] = first;
            assert!(load(&two, &layout).is_err(), "{k} {first}");
        }
        two.firsts = firsts;
        two.firsts.push(699);
        assert!(load(&two, &layout).is_err());
        let mut bad = StateStore::new(layout.clone());
        filled(&mut bad, 0, 3);
        set(&mut bad.views, 0, 99);
        assert!(load(&bad, &layout).is_err());
        // One byte too long, for a state that does not start its segment.
        let mut longer = StateStore::new(layout.clone());
        filled(&mut longer, 0, 3);
        let len = longer.bytes(2).len() as u32;
        set(&mut longer.views, 2, len + 1);
        assert!(load(&longer, &layout).is_err());
        // (A view as long as the whole state would be allowed.)
        let len = bad.bytes(0).len() as u32;
        set(&mut bad.views, 0, len);
        assert!(load(&bad, &layout).is_ok());
        // A full segment loads; one that claims more bytes than room does not.
        let mut o = Out::new(Vec::new());
        o.bool(false).unwrap();
        o.len(1).unwrap();
        o.u8(0).unwrap();
        o.len(2).unwrap();
        o.bytes(&[1, 2]).unwrap();
        o.u32s(&[0]).unwrap();
        for list in [&[0, 1][..], &[]] {
            let mut c = Column::default();
            c.extend_from_slice(list);
            c.save(&mut o).unwrap();
        }
        let data = o.finish().unwrap();
        let full = StateStore::load(lay(1), &mut In(&data[..]), NO_FILES.as_ref()).unwrap();
        assert_eq!((full.bytes(0), full.bytes(1)), (&[1][..], &[2][..]));
        let mut o = Out::new(Vec::new());
        o.bool(false).unwrap();
        o.len(1).unwrap();
        o.u8(0).unwrap();
        o.len(1).unwrap();
        o.bytes(&[1, 2]).unwrap();
        let data = o.finish().unwrap();
        assert!(StateStore::load(lay(1), &mut In(&data[..]), NO_FILES.as_ref()).is_err());
        let mut o = Out::new(Vec::new());
        o.bool(false).unwrap();
        o.len(1).unwrap();
        o.u8(7).unwrap();
        let data = o.finish().unwrap();
        assert!(StateStore::load(lay(1), &mut In(&data[..]), NO_FILES.as_ref()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn states_can_live_on_disk_and_come_back() {
        let d = crate::disk::tests::temp_dir("store");
        let path = d.join(STATES);
        let layout = Layout::new(2, &[1]);
        let mut mem = StateStore::new(layout.clone());
        let mut st = StateStore::new(layout.clone());
        st.store_in(&d).unwrap();
        filled(&mut mem, 0, 900);
        filled(&mut st, 0, 900);
        let before = st.memory();
        st.settle();
        assert_eq!(st.memory(), before, "it keeps the room for new entries");
        for name in [STARTS, VIEWS] {
            assert_eq!(std::fs::metadata(d.join(name)).unwrap().len(), 900 * 4);
        }
        same_store(&mem, &st);
        let on_disk = st
            .segments
            .iter()
            .filter(|s| matches!(s, Seg::Disk { .. }))
            .count();
        assert_eq!(on_disk, st.segments.len() - 1, "all but the last");
        assert!(st.memory() < mem.memory());
        assert_eq!(st.disk_error(), None);
        let data = saved(&st);
        let mut back = StateStore::load(layout.clone(), &mut In(&data[..]), &d).unwrap();
        same_store(&st, &back);
        filled(&mut back, 800, 1200);
        filled(&mut mem, 800, 1200);
        back.settle();
        same_store(&mem, &back);
        // Resumed from before anything was written, it still goes to disk.
        drop((st, back));
        let mut early = StateStore::new(layout.clone());
        early.store_in(&d).unwrap();
        filled(&mut early, 0, 3);
        let nothing = saved(&early);
        drop(early);
        let mut early = StateStore::load(layout.clone(), &mut In(&nothing[..]), &d).unwrap();
        filled(&mut early, 0, 900);
        assert!(matches!(early.segments[0], Seg::Disk { .. }));
        // After a failed write, a checkpoint can still find what is there.
        let spill = early.spill.as_mut().unwrap();
        spill.broken = true;
        let sealed = early.segments.len();
        filled(&mut early, 900, 4000);
        assert!(early.segments.len() > sealed + 1);
        assert!(matches!(early.segments[sealed], Seg::Mem(_)));
        let broken = saved(&early);
        let back = StateStore::load(layout.clone(), &mut In(&broken[..]), &d).unwrap();
        same_store(&early, &back);
        assert!(!back.spill.as_ref().unwrap().broken, "it tries again");
        let data = saved(&back);
        // Without ignored variables there are no views to keep.
        assert!(d.join(VIEWS).exists());
        std::fs::remove_file(d.join(VIEWS)).unwrap();
        StateStore::new(lay(2)).store_in(&d).unwrap();
        assert!(!d.join(VIEWS).exists());
        // A state file that changed since is refused, as is one that
        // cannot be opened.
        std::fs::write(&path, vec![0xAB; 1 << 20]).unwrap();
        assert!(StateStore::load(layout.clone(), &mut In(&data[..]), &d).is_err());
        assert!(StateStore::load(layout.clone(), &mut In(&data[..]), NO_FILES.as_ref()).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_full_disk_keeps_states_in_memory() {
        let mut st = StateStore::new(lay(2));
        st.spill = Some(crate::disk::Spill::full());
        filled(&mut st, 0, 900);
        assert!(st.disk_error().is_some());
        assert!(st.segments.iter().all(|s| matches!(s, Seg::Mem(_))));
        let mut mem = StateStore::new(lay(2));
        filled(&mut mem, 0, 900);
        same_store(&mem, &st);
        assert!(st.spill.as_ref().unwrap().broken, "it does not try again");
        // (The device that stands for a full disk cannot be flushed.)
        st.spill = None;
        let data = saved(&st);
        let back = StateStore::load(lay(2), &mut In(&data[..]), NO_FILES.as_ref()).unwrap();
        same_store(&mem, &back);
    }

    #[test]
    fn segments_grow_with_the_store() {
        let mut st = StateStore::new(lay(1));
        for i in 0..3000i64 {
            let mut b = Vec::new();
            encode(&[Value::Int(i + 1000)], &lay(1), &mut b);
            st.insert(&b, b.len(), hash(&b));
        }
        let caps: Vec<usize> = st.segments.iter().map(Seg::size).collect();
        assert_eq!(caps[..4], [1024, 1024, 2048, 4096]);
        assert!(caps[4..].iter().all(|&c| c == SEGMENT), "{caps:?}");
        assert_eq!(st.segment_size(SEGMENT + 1), SEGMENT + 1);
    }

    #[test]
    fn reserving_makes_room_without_growing_later() {
        let mut t = Table::new(16);
        t.reserve(11);
        assert_eq!(t.entries.len(), 16);
        t.reserve(12);
        assert_eq!(t.entries.len(), 32);
        let cap = t.entries.len();
        for id in 0..12 {
            let h = hash(&[id as u8]);
            let pos = t.find(h, |_| false).expect_err("new");
            t.put(pos, h, id);
        }
        assert_eq!(t.entries.len(), cap, "room was made before");
        t.reserve(0);
        assert_eq!(t.entries.len(), cap);
        t.reserve(11);
        assert_eq!(t.entries.len(), cap);
        t.reserve(12);
        assert_eq!(t.entries.len(), cap * 2);
        let mut t = Table::new(16);
        t.reserve(100);
        assert_eq!(t.entries.len(), 256, "grows as often as needed");
    }

    #[test]
    fn a_state_larger_than_a_segment_gets_its_own() {
        let mut st = StateStore::new(lay(1));
        let big = Value::list(
            (0..(SEGMENT as i64 / 2))
                .map(|_| Value::Int(1000))
                .collect(),
        );
        let mut b = Vec::new();
        encode(std::slice::from_ref(&big), &lay(1), &mut b);
        assert!(b.len() > SEGMENT);
        let mut small = Vec::new();
        encode(&[Value::Int(1)], &lay(1), &mut small);
        st.insert(&small, small.len(), hash(&small));
        let (id, _) = st.insert(&b, b.len(), hash(&b));
        assert_eq!(st.bytes(id), &b[..]);
        st.insert(&small, small.len(), 3);
        let (id2, new) = st.insert(&[TRUE], 1, 5);
        assert!(new);
        assert_eq!(st.bytes(id2), &[TRUE]);
    }

    #[test]
    fn view_comparison_covers_unaligned_windows_and_tails() {
        let data: Vec<_> = (0..128u8).map(|i| i.wrapping_mul(37)).collect();
        for n in 0..=96 {
            for offset in 0..16 {
                let a = &data[offset..offset + n];
                let mut copy = [0u8; 128];
                let b = &mut copy[15 - offset..][..n];
                b.copy_from_slice(a);
                assert!(equal_view(a, b));
                assert!(!equal_view(a, &data[..n + 1]));
                for i in 0..n {
                    b[i] ^= 0x80;
                    assert!(!equal_view(a, b), "length {n}, byte {i}");
                    b[i] ^= 0x80;
                }
            }
        }
    }

    /// Fixed values, so the hash (and with it the table layout) does not
    /// change by accident; every length class is covered.
    #[test]
    fn hashes_are_stable() {
        let data: Vec<u8> = (0..100u8).map(|i| i.wrapping_mul(37) ^ 0x5a).collect();
        let want: [(usize, u64); 12] = [
            (0, 0x5ec06f4c67f353ef),
            (1, 0xcca7f8cad58a020f),
            (7, 0x4644530342f5c581),
            (8, 0xc21213e7af54d003),
            (9, 0xa08bec8a60b68626),
            (31, 0x862f5ebc40bfba82),
            (32, 0x31842f5b0b002515),
            (33, 0x21ede003bf7830d8),
            (40, 0xdd7d634baefcc5d6),
            (63, 0xaba70b6686d4309a),
            (64, 0x4e25c5fdaebe5d11),
            (100, 0x27635acb0aff297e),
        ];
        for (n, h) in want {
            assert_eq!(hash(&data[..n]), h, "{n}");
        }
    }

    #[test]
    fn the_table_stays_between_three_eighths_and_three_quarters_full() {
        let mut t = Table::new(1024);
        assert_eq!(t.bytes(), 1024 * 8);
        for id in 0..5000u32 {
            let h = hash(&id.to_le_bytes());
            let pos = t.find(h, |_| false).expect_err("new");
            t.put(pos, h, id);
            let cap = t.entries.len();
            assert!(cap.is_power_of_two());
            assert_eq!(t.bytes(), cap * 8);
            assert!(t.len * 4 < cap * 3, "{} of {cap}", t.len);
            assert!(cap == 1024 || t.len * 8 >= cap * 3, "{} of {cap}", t.len);
            let e = t.entries[pos..].iter().chain(&t.entries[..pos]);
            assert!(e
                .clone()
                .any(|&e| e == (h >> 32) << 32 | (u64::from(id) + 1)));
        }
    }

    #[test]
    fn memory_counts_every_part() {
        let mut st = StateStore::new(Layout::new(2, &[1]));
        assert!(st.is_empty());
        let mut seen = 0;
        for i in 0..2000i64 {
            let mut b = Vec::new();
            let view = encode(&[Value::Int(i), Value::Int(-i)], st.layout(), &mut b);
            st.insert(&b, view, hash(&b[..view]));
            seen += 1;
        }
        assert!(!st.is_empty());
        assert_eq!(st.len(), seen);
        let segments: usize = st.segments.iter().map(Seg::memory).sum();
        assert!(st.segments.len() > 1, "small test segments fill up");
        assert!(st.segments.len() < 10);
        assert_eq!(
            st.memory(),
            segments
                + st.firsts.capacity() * 4
                + st.starts.memory()
                + st.views.memory()
                + st.tables.iter().map(Table::bytes).sum::<usize>()
        );
        for i in 0..2000i64 {
            let v = st.get(i as u32);
            assert_eq!(&*v, &[Value::Int(i), Value::Int(-i)]);
        }
    }

    #[test]
    fn encoding_appends_to_what_is_there() {
        let two = Layout::new(2, &[1]);
        let mut alone = Vec::new();
        let v1 = encode(&[Value::Int(5), Value::Int(6)], &two, &mut alone);
        let mut after = vec![9, 9, 9];
        let v2 = encode(&[Value::Int(5), Value::Int(6)], &two, &mut after);
        assert_eq!(v1, v2);
        assert_eq!(&after[3..], &alone[..]);
        let mut whole = vec![7];
        let v3 = encode(&[Value::Int(5)], &lay(1), &mut whole);
        assert_eq!(v3, whole.len() - 1);
    }
}
