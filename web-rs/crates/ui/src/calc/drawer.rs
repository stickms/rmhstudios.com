//! Which folders of the /ventures drawer are shut (`components/hubs/use-drawer.ts`), a bit a folder.

/// Once the drawer sets out from one folder to another: everything on the way is shut, and so is a folder further on
/// until it has stayed in front. One that comes back up was open when it went, and comes back open.
pub fn shut_on_the_way(was: u32, from: usize, to: usize) -> u32 {
    let mut next = was;
    for at in from.min(to) + 1..from.max(to) {
        next |= 1 << at;
    }
    if to > from {
        next |= 1 << to;
    } else if to < from {
        next &= !(1 << to);
    }
    next
}

#[cfg(test)]
mod tests {
    use super::shut_on_the_way as shut;

    #[test]
    fn folders_on_the_way_are_shut_and_one_coming_back_is_open() {
        assert_eq!(shut(0, 0, 1), 0b10);
        assert_eq!(shut(0, 0, 3), 0b1110);
        assert_eq!(shut(0b1110, 3, 0), 0b1110);
        assert_eq!(shut(0b1110, 3, 1), 0b1100);
        assert_eq!(shut(0b100, 2, 2), 0b100);
    }
}
