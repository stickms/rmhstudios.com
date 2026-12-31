//! The public form of what a player has (`sim/items/loadout.ts`, `encodeItems` and `decodeItems`): the `items` field of
//! a player's record, `/` between the items, each
//! `<slot><defindex>[w][s<style>][p<paint>][e<effect>][f][k<kit>.<wear>.<seed>][x<sheen>[.<killstreaker>]]`. The slot is
//! P S M D E B, A for the action item and C for a cosmetic.

/// An item as everybody sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PublicItem {
    pub item: i32,
    /// Worn in a weapon's place.
    pub worn: bool,
    pub style: Option<i32>,
    pub paint: Option<i32>,
    pub effect: Option<i32>,
    pub festive: bool,
    /// A war paint: which, its wear and its seed.
    pub kit: Option<(i32, i32, i32)>,
    pub sheen: Option<i32>,
    pub streaker: Option<i32>,
}

impl From<i32> for PublicItem {
    fn from(item: i32) -> Self {
        Self { item, ..Self::default() }
    }
}

/// Digits from the start of `text`, and what is after them.
fn number(text: &str) -> Option<(i32, &str)> {
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    Some((text[..end].parse().ok()?, &text[end..]))
}
/// The number after a letter, when the letter is next.
fn after<'a>(text: &'a str, letter: char) -> Option<(Option<i32>, &'a str)> {
    match text.strip_prefix(letter) {
        Some(rest) => number(rest).map(|(n, rest)| (Some(n), rest)),
        None => Some((None, text)),
    }
}

impl PublicItem {
    pub fn encode(&self, slot: char) -> String {
        let mut s = format!("{slot}{}", self.item);
        if self.worn {
            s.push('w');
        }
        for (letter, value) in [('s', self.style), ('p', self.paint), ('e', self.effect)] {
            if let Some(value) = value {
                s += &format!("{letter}{value}");
            }
        }
        if self.festive {
            s.push('f');
        }
        if let Some((kit, wear, seed)) = self.kit {
            s += &format!("k{kit}.{wear}.{seed}");
        }
        if let Some(sheen) = self.sheen {
            s += &format!("x{sheen}");
            if let Some(streaker) = self.streaker {
                s += &format!(".{streaker}");
            }
        }
        s
    }

    fn decode(text: &str) -> Option<(char, Self)> {
        let slot = text.chars().next().filter(|c| "PSMDEBAC".contains(*c))?;
        let (item, rest) = number(&text[1..])?;
        let (worn, rest) = rest.strip_prefix('w').map_or((false, rest), |rest| (true, rest));
        let (style, rest) = after(rest, 's')?;
        let (paint, rest) = after(rest, 'p')?;
        let (effect, rest) = after(rest, 'e')?;
        let (festive, rest) = rest.strip_prefix('f').map_or((false, rest), |rest| (true, rest));
        let (kit, rest) = after(rest, 'k')?;
        let (kit, rest) = match kit {
            Some(kit) => {
                let (wear, rest) = number(rest.strip_prefix('.')?)?;
                let (seed, rest) = number(rest.strip_prefix('.')?)?;
                (Some((kit, wear, seed)), rest)
            }
            None => (None, rest),
        };
        let (sheen, rest) = after(rest, 'x')?;
        let (streaker, rest) = if sheen.is_some() { after(rest, '.')? } else { (None, rest) };
        rest.is_empty().then_some((slot, Self { item, worn, style, paint, effect, festive, kit, sheen, streaker }))
    }
}

/// All of a player's items with their slots. What cannot be read is left out.
pub fn decode_items(items: &str) -> impl Iterator<Item = (char, PublicItem)> + '_ {
    items.split('/').filter_map(PublicItem::decode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_read_as_they_are_written() {
        let all = "P200s1p5027f/S133w/M4k12.3.99x2.2003/C940e13/A241x7";
        let read: Vec<_> = decode_items(all).collect();
        assert_eq!(read.len(), 5);
        assert_eq!(read[1].1, PublicItem { item: 133, worn: true, ..Default::default() });
        assert_eq!(read[2].1.kit, Some((12, 3, 99)));
        assert_eq!(read.iter().map(|(slot, item)| item.encode(*slot)).collect::<Vec<_>>().join("/"), all);
        assert_eq!(decode_items("P/Z1/P1q/P1k2.3/P1f2/C1é").count(), 0);
    }
}
