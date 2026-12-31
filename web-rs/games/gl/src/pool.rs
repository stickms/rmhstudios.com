//! Where a scene keeps things, and the numbers that name them.

use std::marker::PhantomData;

/// Names one thing of a [`Scene`](crate::Scene). Of a thing that was taken out it names nothing, ever again.
pub struct Id<T> {
    pub(crate) at: u32,
    pub(crate) turn: u32,
    what: PhantomData<fn() -> T>,
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        (self.at, self.turn) == (other.at, other.turn)
    }
}
impl<T> Eq for Id<T> {}
impl<T> std::hash::Hash for Id<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.at, self.turn).hash(state);
    }
}
impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Id<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.at, self.turn).cmp(&(other.at, other.turn))
    }
}
impl<T> std::fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}.{}", self.at, self.turn)
    }
}

struct Slot<T> {
    turn: u32,
    /// Another number after each change: what the graphics card has is compared with it.
    version: u32,
    value: Option<T>,
}

pub(crate) struct Pool<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
}

impl<T> Default for Pool<T> {
    fn default() -> Self {
        Self { slots: Vec::new(), free: Vec::new() }
    }
}

impl<T> Pool<T> {
    pub fn add(&mut self, value: T) -> Id<T> {
        if let Some(at) = self.free.pop() {
            let slot = &mut self.slots[at as usize];
            slot.value = Some(value);
            slot.version += 1;
            return Id { at, turn: slot.turn, what: PhantomData };
        }
        self.slots.push(Slot { turn: 0, version: 1, value: Some(value) });
        Id { at: self.slots.len() as u32 - 1, turn: 0, what: PhantomData }
    }

    pub fn get(&self, id: Id<T>) -> Option<&T> {
        self.slots.get(id.at as usize).filter(|slot| slot.turn == id.turn)?.value.as_ref()
    }

    /// To change it: it counts as changed.
    pub fn get_mut(&mut self, id: Id<T>) -> Option<&mut T> {
        let slot = self.slots.get_mut(id.at as usize).filter(|slot| slot.turn == id.turn)?;
        slot.version += 1;
        slot.value.as_mut()
    }

    pub fn take(&mut self, id: Id<T>) -> Option<T> {
        let slot = self.slots.get_mut(id.at as usize).filter(|slot| slot.turn == id.turn)?;
        let had = slot.value.take()?;
        slot.turn += 1;
        slot.version += 1;
        self.free.push(id.at);
        Some(had)
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn version(&self, id: Id<T>) -> u32 {
        self.slots.get(id.at as usize).map_or(0, |slot| slot.version)
    }

    /// Whether a place still holds what it held at that turn.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn alive(&self, at: usize, turn: u32) -> bool {
        self.slots.get(at).is_some_and(|slot| slot.turn == turn && slot.value.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_never_given_twice() {
        let mut pool = Pool::default();
        let a = pool.add('a');
        assert_eq!(pool.take(a), Some('a'));
        let b = pool.add('b');
        assert_eq!((pool.get(a), pool.get(b)), (None, Some(&'b')));
        assert_ne!(a, b);
        let was = pool.version(b);
        *pool.get_mut(b).unwrap() = 'c';
        assert_ne!(pool.version(b), was);
    }
}
