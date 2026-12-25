//! Best sets of an exercise.

use std::cmp::Reverse;

/// One set that was done. `None` as weight means that none was entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoneSet {
    pub reps: u32,
    pub weight_g: Option<i64>,
    pub completed_at_ms: i64,
}

/// The position of the set with the most weight, then the most repetitions, then the earliest.
#[must_use]
pub fn heaviest(sets: &[DoneSet]) -> Option<usize> {
    let weighted = sets.iter().enumerate().filter(|(_, set)| set.weight_g.is_some());
    weighted.max_by_key(|(_, set)| (set.weight_g, set.reps, Reverse(set.completed_at_ms))).map(|(n, _)| n)
}

/// The position of the set with the most repetitions among those without a weight, then the earliest.
#[must_use]
pub fn most_reps(sets: &[DoneSet]) -> Option<usize> {
    let plain = sets.iter().enumerate().filter(|(_, set)| set.weight_g.is_none());
    plain.max_by_key(|(_, set)| (set.reps, Reverse(set.completed_at_ms))).map(|(n, _)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_go_to_more_repetitions_and_then_to_the_earliest() {
        let set = |weight_g, reps, completed_at_ms| DoneSet { reps, weight_g, completed_at_ms };
        let sets = [
            set(Some(60_000), 5, 1),
            set(None, 12, 2),
            set(Some(60_000), 8, 4),
            set(Some(60_000), 8, 3),
            set(None, 12, 1),
            set(Some(50_000), 20, 5),
        ];
        assert_eq!((heaviest(&sets), most_reps(&sets)), (Some(3), Some(4)));
        assert_eq!((heaviest(&sets[1..2]), most_reps(&sets[..1])), (None, None));
    }
}
