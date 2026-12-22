//! Sets and maps kept as sorted arrays.
//!
//! The sets and maps of a model are small, and a state holds many of them,
//! so a flat sorted array beats a B-tree: one allocation instead of a node
//! per few elements, copies are a single `memcpy`-like clone, iteration and
//! comparison walk contiguous memory, and decoding a stored state (whose
//! elements are already in order) builds one directly. Lookups are binary
//! searches; insertions shift the elements after the new one, which is
//! cheap at these sizes.
//!
//! Ordering, equality and hashing are those of the sorted element sequence,
//! the same as for `BTreeSet` and `BTreeMap`.

use std::borrow::Borrow;

/// A set of distinct elements, in increasing order.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct SortedSet<T>(Vec<T>);

impl<T: Ord> SortedSet<T> {
    pub const fn new() -> SortedSet<T> {
        SortedSet(Vec::new())
    }

    /// A set from elements already in strictly increasing order.
    pub fn from_sorted(v: Vec<T>) -> SortedSet<T> {
        debug_assert!(v.windows(2).all(|w| w[0] < w[1]));
        SortedSet(v)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }

    pub fn as_slice(&self) -> &[T] {
        &self.0
    }

    pub fn contains<Q: Ord + ?Sized>(&self, x: &Q) -> bool
    where
        T: Borrow<Q>,
    {
        self.0.binary_search_by(|e| e.borrow().cmp(x)).is_ok()
    }

    /// Adds `x`; returns whether it was new.
    pub fn insert(&mut self, x: T) -> bool {
        match self.0.binary_search(&x) {
            Ok(_) => false,
            Err(i) => {
                self.0.insert(i, x);
                true
            }
        }
    }

    /// Removes `x`; returns whether it was there.
    pub fn remove<Q: Ord + ?Sized>(&mut self, x: &Q) -> bool
    where
        T: Borrow<Q>,
    {
        match self.0.binary_search_by(|e| e.borrow().cmp(x)) {
            Ok(i) => {
                self.0.remove(i);
                true
            }
            Err(_) => false,
        }
    }

    /// The elements from `x` on.
    pub fn starting_at(&self, x: &T) -> std::slice::Iter<'_, T> {
        self.0[self.0.partition_point(|e| e < x)..].iter()
    }

    pub fn first(&self) -> Option<&T> {
        self.0.first()
    }

    pub fn last(&self) -> Option<&T> {
        self.0.last()
    }

    pub fn is_subset(&self, other: &SortedSet<T>) -> bool {
        // Both are sorted: one merge pass.
        let mut it = other.0.iter();
        'outer: for x in &self.0 {
            for y in it.by_ref() {
                match y.cmp(x) {
                    std::cmp::Ordering::Less => continue,
                    std::cmp::Ordering::Equal => continue 'outer,
                    std::cmp::Ordering::Greater => return false,
                }
            }
            return false;
        }
        true
    }
}

impl<T: Ord> Extend<T> for SortedSet<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.0.extend(iter);
        self.0.sort();
        self.0.dedup();
    }
}

impl<T: Ord> FromIterator<T> for SortedSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> SortedSet<T> {
        let mut v: Vec<T> = iter.into_iter().collect();
        // Elements often come in order already (decoding, ranges).
        if !v.windows(2).all(|w| w[0] < w[1]) {
            v.sort();
            v.dedup();
        }
        SortedSet(v)
    }
}

impl<T: Ord, const N: usize> From<[T; N]> for SortedSet<T> {
    fn from(a: [T; N]) -> SortedSet<T> {
        a.into_iter().collect()
    }
}

impl<T> IntoIterator for SortedSet<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a SortedSet<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

/// A map with distinct keys, in increasing key order.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct SortedMap<K, V>(Vec<(K, V)>);

impl<K: Ord, V> SortedMap<K, V> {
    pub const fn new() -> SortedMap<K, V> {
        SortedMap(Vec::new())
    }

    /// A map from entries already in strictly increasing key order.
    pub fn from_sorted(v: Vec<(K, V)>) -> SortedMap<K, V> {
        debug_assert!(v.windows(2).all(|w| w[0].0 < w[1].0));
        SortedMap(v)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn find<Q: Ord + ?Sized>(&self, k: &Q) -> Result<usize, usize>
    where
        K: Borrow<Q>,
    {
        self.0.binary_search_by(|(e, _)| e.borrow().cmp(k))
    }

    pub fn get<Q: Ord + ?Sized>(&self, k: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.find(k).ok().map(|i| &self.0[i].1)
    }

    pub fn get_mut<Q: Ord + ?Sized>(&mut self, k: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        self.find(k).ok().map(|i| &mut self.0[i].1)
    }

    pub fn contains_key<Q: Ord + ?Sized>(&self, k: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.find(k).is_ok()
    }

    /// Sets the value of `k`; returns the value it had.
    pub fn insert(&mut self, k: K, v: V) -> Option<V> {
        match self.find(&k) {
            Ok(i) => Some(std::mem::replace(&mut self.0[i].1, v)),
            Err(i) => {
                self.0.insert(i, (k, v));
                None
            }
        }
    }

    pub fn remove<Q: Ord + ?Sized>(&mut self, k: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        self.find(k).ok().map(|i| self.0.remove(i).1)
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter(self.0.iter())
    }

    pub fn keys(&self) -> impl ExactSizeIterator<Item = &K> + DoubleEndedIterator + Clone {
        self.0.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl ExactSizeIterator<Item = &V> + DoubleEndedIterator + Clone {
        self.0.iter().map(|(_, v)| v)
    }
}

/// The entries of a [`SortedMap`], as `(&key, &value)`.
#[derive(Clone)]
pub struct Iter<'a, K, V>(std::slice::Iter<'a, (K, V)>);

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(k, v)| (k, v))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<K, V> ExactSizeIterator for Iter<'_, K, V> {}

impl<K, V> DoubleEndedIterator for Iter<'_, K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back().map(|(k, v)| (k, v))
    }
}

impl<K: Ord, V> FromIterator<(K, V)> for SortedMap<K, V> {
    /// Later entries replace earlier ones with the same key, as for
    /// `BTreeMap`.
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> SortedMap<K, V> {
        let mut v: Vec<(K, V)> = iter.into_iter().collect();
        if !v.windows(2).all(|w| w[0].0 < w[1].0) {
            // Stable, so equal keys keep their order; then the last wins.
            v.sort_by(|a, b| a.0.cmp(&b.0));
            let mut out: Vec<(K, V)> = Vec::with_capacity(v.len());
            for e in v {
                match out.last_mut() {
                    Some(l) if l.0 == e.0 => *l = e,
                    _ => out.push(e),
                }
            }
            v = out;
        }
        SortedMap(v)
    }
}

impl<'a, K, V> IntoIterator for &'a SortedMap<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;
    fn into_iter(self) -> Self::IntoIter {
        Iter(self.0.iter())
    }
}

impl<K, V> IntoIterator for SortedMap<K, V> {
    type Item = (K, V);
    type IntoIter = std::vec::IntoIter<(K, V)>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn sets_behave_like_btree_sets() {
        let mut s: SortedSet<i32> = [5, 1, 3, 1].into();
        let mut b: BTreeSet<i32> = [5, 1, 3, 1].into();
        assert_eq!(s.as_slice(), &[1, 3, 5]);
        for x in [4, 3, 0, 9, 9, 2] {
            assert_eq!(s.insert(x), b.insert(x));
        }
        for x in [3, 7, 0] {
            assert_eq!(s.remove(&x), b.remove(&x));
        }
        assert!(s.iter().eq(b.iter()));
        assert!((&s).into_iter().eq(b.iter()));
        assert_eq!(s.len(), b.len());
        assert!(!s.is_empty() && SortedSet::<i32>::new().is_empty());
        assert_eq!((s.first(), s.last()), (b.first(), b.last()));
        for x in -1..11 {
            assert_eq!(s.contains(&x), b.contains(&x));
        }
        assert!(s.starting_at(&4).eq(b.range(4..)));
        assert!(s.starting_at(&3).eq(b.range(3..)));
        s.extend([8, 2, 6]);
        b.extend([8, 2, 6]);
        assert!(s.clone().into_iter().eq(b.clone()));
        assert_eq!(SortedSet::from_sorted(vec![1, 2]), [2, 1].into());
        // Repeats in order are dropped too.
        assert_eq!(SortedSet::from([1, 1]).as_slice(), &[1]);
        assert_eq!(SortedSet::from([1, 1, 2]).as_slice(), &[1, 2]);
    }

    #[test]
    fn subsets_merge_in_one_pass() {
        let s = |v: &[i32]| v.iter().copied().collect::<SortedSet<i32>>();
        assert!(s(&[]).is_subset(&s(&[])));
        assert!(s(&[]).is_subset(&s(&[1])));
        assert!(!s(&[1]).is_subset(&s(&[])));
        assert!(s(&[2, 4]).is_subset(&s(&[1, 2, 3, 4])));
        assert!(!s(&[2, 5]).is_subset(&s(&[1, 2, 3, 4])));
        assert!(!s(&[0, 2]).is_subset(&s(&[1, 2])));
        assert!(!s(&[2, 3]).is_subset(&s(&[1, 2, 4])));
        assert!(s(&[1, 2]).is_subset(&s(&[1, 2])));
    }

    #[test]
    fn order_and_hash_follow_the_elements() {
        use std::hash::{BuildHasher, BuildHasherDefault};
        let s = |v: &[i32]| v.iter().copied().collect::<SortedSet<i32>>();
        assert!(s(&[1, 2]) < s(&[1, 3]) && s(&[1]) < s(&[1, 2]) && s(&[0, 9]) < s(&[1]));
        assert_eq!(s(&[2, 1]), s(&[1, 2]));
        let h = BuildHasherDefault::<crate::fxhash::FxHasher>::default();
        assert_eq!(h.hash_one(s(&[2, 1])), h.hash_one(s(&[1, 2])));
    }

    #[test]
    fn maps_behave_like_btree_maps() {
        let pairs = [(3, 'c'), (1, 'a'), (3, 'z'), (2, 'b')];
        let mut m: SortedMap<i32, char> = pairs.into_iter().collect();
        let mut b: BTreeMap<i32, char> = pairs.into_iter().collect();
        assert!(m.iter().eq(b.iter()));
        assert_eq!(m.insert(5, 'e'), b.insert(5, 'e'));
        assert_eq!(m.insert(1, 'x'), b.insert(1, 'x'));
        assert_eq!(m.insert(0, 'o'), b.insert(0, 'o'));
        assert_eq!(m.remove(&2), b.remove(&2));
        assert_eq!(m.remove(&9), b.remove(&9));
        *m.get_mut(&3).unwrap() = 'y';
        *b.get_mut(&3).unwrap() = 'y';
        assert_eq!(m.get_mut(&4), None);
        for k in -1..7 {
            assert_eq!(m.get(&k), b.get(&k));
            assert_eq!(m.contains_key(&k), b.contains_key(&k));
        }
        assert!(m.keys().eq(b.keys()) && m.values().eq(b.values()));
        assert!(m.iter().rev().eq(b.iter().rev()));
        assert_eq!(m.iter().len(), b.len());
        assert!((&m).into_iter().eq(b.iter()));
        assert_eq!((m.len(), m.is_empty()), (b.len(), false));
        assert!(SortedMap::<i32, i32>::new().is_empty());
        assert!(m.clone().into_iter().eq(b.clone()));
        assert_eq!(
            SortedMap::from_sorted(vec![(1, 2), (3, 4)]),
            [(3, 4), (1, 2)].into_iter().collect()
        );
        // Repeated keys in order: the last value wins.
        let rep: SortedMap<i32, char> = [(1, 'a'), (1, 'b')].into_iter().collect();
        assert!(rep.iter().eq([(&1, &'b')]));
        let rep: SortedMap<i32, char> = [(1, 'a'), (1, 'b'), (2, 'c')].into_iter().collect();
        assert!(rep.iter().eq([(&1, &'b'), (&2, &'c')]));
        // In order already: kept as given.
        let sorted: SortedMap<i32, i32> = [(1, 1), (2, 2)].into_iter().collect();
        assert!(sorted.iter().eq([(&1, &1), (&2, &2)]));
    }
}
