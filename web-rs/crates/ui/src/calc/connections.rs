//! The rules of a Connections guess (`lib/party/connections-practice.ts`), for an author trying their own grid in the
//! browser: nothing is sent. The server judges everybody else's guesses by the same rules.

pub const MISTAKES: usize = 4;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Group {
    pub label: String,
    pub items: Vec<String>,
}

/// Every viewer sees the same shuffled order for a grid: an FNV-style hash of its id and each item.
pub fn stable_order(seed: &str, mut items: Vec<String>) -> Vec<String> {
    let hash = |item: &str| {
        seed.encode_utf16()
            .chain(item.encode_utf16())
            .fold(0x811c_9dc5_u32, |x, unit| (x ^ u32::from(unit)).wrapping_mul(0x0100_0193))
    };
    items.sort_by_key(|item| hash(item));
    items
}

#[derive(Clone, Default)]
pub struct Play {
    pub found: Vec<usize>,
    pub mistakes: usize,
}

impl Play {
    pub fn solved(&self) -> bool {
        self.found.len() == 4
    }

    pub fn failed(&self) -> bool {
        self.mistakes >= MISTAKES
    }
}

#[derive(PartialEq, Debug)]
pub enum Judged {
    /// Not four different items of what is left, or the play is over.
    Invalid,
    Hit,
    Miss {
        one_away: bool,
    },
}

/// Judges one guess and moves the play on.
pub fn judge(groups: &[Group], play: &mut Play, picked: &[String]) -> Judged {
    let picked: Vec<String> = picked.iter().map(|i| i.to_lowercase()).collect();
    let mut unlike = picked.clone();
    unlike.sort();
    unlike.dedup();
    let among = |group: &Group| group.items.iter().filter(|i| picked.contains(&i.to_lowercase())).count();
    let known = groups.iter().map(among).sum::<usize>() >= 4;
    let used = play.found.iter().any(|&at| groups.get(at).is_some_and(|g| among(g) > 0));
    if unlike.len() != 4 || !known || used || play.solved() || play.failed() {
        return Judged::Invalid;
    }
    let hit = (0..groups.len()).find(|at| !play.found.contains(at) && among(&groups[*at]) == 4);
    if let Some(at) = hit {
        play.found.push(at);
        return Judged::Hit;
    }
    play.mistakes += 1;
    Judged::Miss { one_away: groups.iter().any(|g| among(g) == 3) }
}

/// A title and four groups that can be published: the checks the server's schema makes.
pub fn complete(title: &str, groups: &[Group]) -> bool {
    let trimmed = |s: &String| s.trim().to_lowercase();
    let mut items: Vec<String> = groups.iter().flat_map(|g| g.items.iter().map(trimmed)).collect();
    let mut labels: Vec<String> = groups.iter().map(|g| trimmed(&g.label)).collect();
    let filled = items.len() == 16 && items.iter().all(|i| !i.is_empty());
    let named = groups.len() == 4 && labels.iter().all(|l| l.chars().count() >= 2);
    items.sort();
    items.dedup();
    labels.sort();
    labels.dedup();
    title.trim().chars().count() >= 3 && filled && named && items.len() == 16 && labels.len() == 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Vec<Group> {
        ["ab", "cd", "ef", "gh"]
            .iter()
            .map(|g| Group {
                label: (*g).to_owned(),
                items: (1..=4).map(|i| format!("{g}{i}")).collect(),
            })
            .collect()
    }

    fn pick(items: [&str; 4]) -> Vec<String> {
        items.map(str::to_owned).to_vec()
    }

    #[test]
    fn a_guess_is_judged_as_the_server_judges_it() {
        let (grid, mut play) = (grid(), Play::default());
        assert_eq!(judge(&grid, &mut play, &pick(["ab1", "ab2", "ab3", "cd1"])), Judged::Miss { one_away: true });
        assert_eq!(judge(&grid, &mut play, &pick(["AB1", "ab2", "ab3", "ab4"])), Judged::Hit);
        assert_eq!(judge(&grid, &mut play, &pick(["ab1", "cd2", "cd3", "cd4"])), Judged::Invalid);
        assert_eq!((play.found.len(), play.mistakes), (1, 1));
        assert!(complete("Grid", &grid));
    }

    #[test]
    fn the_order_is_the_one_typescript_gives() {
        // `stableOrder('g1', ['a','b','c','d','e'])` in lib/party/connections-practice.ts.
        let items = ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec();
        assert_eq!(stable_order("g1", items), ["e", "d", "a", "c", "b"].map(str::to_owned).to_vec());
    }
}
