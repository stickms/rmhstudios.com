//! A fixed number of things, made once: a free list, and the live ones in a dense list whose order is part of the rules
//! (it is the order they are stepped in).

pub struct Pool<T> {
    items: Vec<T>,
    free: Vec<u16>,
    active: Vec<u16>,
    /// Where each item stands in `active`, or `NONE`.
    slot: Vec<u16>,
}

const NONE: u16 = u16::MAX;

impl<T: Default + Clone> Pool<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            items: vec![T::default(); capacity],
            free: (0..capacity as u16).rev().collect(),
            active: Vec::new(),
            slot: vec![NONE; capacity],
        }
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    /// A fresh one, or None when all are in use.
    pub fn acquire(&mut self) -> Option<&mut T> {
        let i = self.free.pop()?;
        self.slot[usize::from(i)] = self.active.len() as u16;
        self.active.push(i);
        let item = &mut self.items[usize::from(i)];
        *item = T::default();
        Some(item)
    }

    /// The live items in the order they are walked: the last first. Releasing the one in hand is safe.
    pub fn each(&mut self, mut f: impl FnMut(&mut T) -> Keep) {
        let mut k = self.active.len();
        while k > 0 {
            k -= 1;
            let i = self.active[k];
            if f(&mut self.items[usize::from(i)]) == Keep::Release {
                self.release(i);
            }
        }
    }

    /// The indices live now, in the order they are walked.
    pub fn live(&self) -> impl DoubleEndedIterator<Item = u16> + '_ {
        self.active.iter().rev().copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        self.live().map(|i| &self.items[usize::from(i)])
    }

    pub fn at(&self, i: u16) -> &T {
        &self.items[usize::from(i)]
    }

    pub fn at_mut(&mut self, i: u16) -> &mut T {
        &mut self.items[usize::from(i)]
    }

    /// The k-th live item's index, counted from the list's start.
    pub fn index(&self, k: usize) -> u16 {
        self.active[k]
    }

    pub fn release(&mut self, i: u16) {
        let slot = self.slot[usize::from(i)];
        if slot == NONE {
            return;
        }
        let Some(&last) = self.active.last() else { return };
        self.active[usize::from(slot)] = last;
        self.slot[usize::from(last)] = slot;
        self.active.pop();
        self.slot[usize::from(i)] = NONE;
        self.free.push(i);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Yes,
    Release,
}
