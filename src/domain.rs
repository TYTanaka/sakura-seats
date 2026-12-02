use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

pub const ZONES: [(&str, &str); 10] = [
    ("A", "1階中央・前方"),
    ("B", "1階中央・中央"),
    ("C", "1階中央・後方"),
    ("D", "1階左・前方〜中央"),
    ("E", "1階左・後方"),
    ("F", "1階右・前方〜中央"),
    ("G", "1階右・後方"),
    ("H", "2階席"),
    ("I", "2階サイド席"),
    ("W", "車椅子席"),
];
pub const CAREGIVER_SEATS: [&str; 2] = ["1F-10-05", "1F-11-05"];

#[derive(Clone, Debug, Serialize)]
pub struct Seat {
    pub id: String,
    pub zone: String,
    pub floor: i16,
    pub row_no: i16,
    pub seat_no: i16,
    pub section: String,
    pub blocked_view: bool,
    pub enabled: bool,
    pub priority: i16,
}

impl Seat {
    pub fn for_sale(&self) -> bool {
        self.enabled && !self.blocked_view
    }

    pub fn display_name(&self) -> String {
        if self.zone == "W" {
            return if self.seat_no == 1 {
                "車椅子席 L"
            } else {
                "車椅子席 R"
            }
            .into();
        }
        format!("{}階 {}列 {}番", self.floor, self.row_no, self.seat_no)
    }

    pub fn print_name(&self) -> String {
        if self.zone == "W" {
            return if self.seat_no == 1 {
                "Wheelchair L"
            } else {
                "Wheelchair R"
            }
            .into();
        }
        format!(
            "{}F  Row {}  Seat {}",
            self.floor, self.row_no, self.seat_no
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Party {
    pub adults: i16,
    pub children: i16,
}

impl Party {
    pub fn total(self) -> Option<usize> {
        if !(0..=8).contains(&self.adults) || !(0..=8).contains(&self.children) {
            return None;
        }
        let total = self.adults + self.children;
        (1..=8).contains(&total).then_some(total as usize)
    }

    pub fn price(self) -> i32 {
        i32::from(self.adults) * 2_000 + i32::from(self.children) * 1_000
    }
}

#[derive(Clone, Copy)]
pub struct Group {
    pub order: i64,
    pub count: usize,
}

fn contiguous_runs<'a>(seats: impl IntoIterator<Item = &'a Seat>) -> Vec<Vec<&'a Seat>> {
    let mut seats: Vec<_> = seats.into_iter().collect();
    seats.sort_by(|a, b| {
        (a.floor, a.row_no, &a.section, a.seat_no).cmp(&(b.floor, b.row_no, &b.section, b.seat_no))
    });
    let mut runs: Vec<Vec<&Seat>> = Vec::new();
    for seat in seats {
        if let Some(run) = runs.last_mut()
            && let Some(last) = run.last()
            && last.floor == seat.floor
            && last.row_no == seat.row_no
            && last.section == seat.section
            && last.seat_no + 1 == seat.seat_no
        {
            run.push(seat);
            continue;
        }
        runs.push(vec![seat]);
    }
    runs
}

/// Locking and persistence live outside this function. It packs entire groups into physical
/// runs, using tight fits first to preserve contiguous capacity for future reservations.
pub fn allocate<'a>(
    seats: impl IntoIterator<Item = &'a Seat>,
    groups: &[Group],
) -> Option<BTreeMap<i64, Vec<&'a Seat>>> {
    let mut runs = contiguous_runs(seats);
    runs.sort_by_key(|run| (run[0].priority, run[0].row_no, run[0].seat_no));
    let order_priority: BTreeMap<_, _> = groups
        .iter()
        .enumerate()
        .map(|(position, group)| (group.order, position))
        .collect();
    let mut groups = groups.to_vec();
    groups.sort_by_key(|group| std::cmp::Reverse(group.count));
    let mut remaining: Vec<_> = runs.iter().map(Vec::len).collect();
    if groups.iter().map(|group| group.count).sum::<usize>() > remaining.iter().sum() {
        return None;
    }
    let mut choices = vec![0; groups.len()];
    let mut failed = HashSet::new();
    let mut budget = 40_000;
    if !pack(
        &groups,
        0,
        &mut remaining,
        &mut choices,
        &mut failed,
        &mut budget,
    ) {
        return None;
    }
    let mut planned = vec![Vec::new(); runs.len()];
    for (group, index) in groups.iter().copied().zip(choices) {
        planned[index].push(group);
    }
    let mut slots: BTreeMap<usize, Vec<Vec<&Seat>>> = BTreeMap::new();
    for (run, mut groups) in runs.into_iter().zip(planned) {
        groups.sort_by_key(|group| order_priority[&group.order]);
        let mut offset = 0;
        for group in groups {
            slots
                .entry(group.count)
                .or_default()
                .push(run[offset..offset + group.count].to_vec());
            offset += group.count;
        }
    }
    let mut assignments = BTreeMap::new();
    for (count, slots) in slots {
        // Reuse the same occupied runs while giving earlier buyers the better positions.
        for (group, slot) in groups
            .iter()
            .filter(|group| group.count == count)
            .zip(slots)
        {
            assignments.insert(group.order, slot);
        }
    }
    Some(assignments)
}

fn pack(
    groups: &[Group],
    index: usize,
    remaining: &mut [usize],
    choices: &mut [usize],
    failed: &mut HashSet<(usize, Vec<usize>)>,
    budget: &mut usize,
) -> bool {
    let Some(group) = groups.get(index) else {
        return true;
    };
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    let mut signature = remaining.to_vec();
    signature.sort_unstable();
    if failed.contains(&(index, signature.clone())) {
        return false;
    }
    let mut suitable: Vec<_> = (0..remaining.len())
        .filter(|position| remaining[*position] >= group.count)
        .collect();
    suitable.sort_by_key(|position| (remaining[*position], *position));
    let mut last_capacity = None;
    for position in suitable {
        let capacity = remaining[position];
        if last_capacity == Some(capacity) {
            continue;
        }
        last_capacity = Some(capacity);
        remaining[position] -= group.count;
        choices[index] = position;
        if pack(groups, index + 1, remaining, choices, failed, budget) {
            return true;
        }
        remaining[position] = capacity;
    }
    failed.insert((index, signature));
    false
}

pub fn is_contiguous(seats: &[&Seat]) -> bool {
    let runs = contiguous_runs(seats.iter().copied());
    runs.len() == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(id: i16, section: &str) -> Seat {
        Seat {
            id: id.to_string(),
            zone: "A".into(),
            floor: 1,
            row_no: 1,
            seat_no: id,
            section: section.into(),
            blocked_view: false,
            enabled: true,
            priority: 1,
        }
    }

    #[test]
    fn seats_across_an_aisle_or_gap_are_not_a_group() {
        let seats = [seat(4, "L"), seat(5, "L"), seat(6, "C"), seat(8, "C")];
        assert!(allocate(&seats, &[Group { order: 1, count: 3 }]).is_none());
        assert!(allocate(&seats, &[Group { order: 1, count: 2 }]).is_some());
    }

    #[test]
    fn groups_that_do_not_fit_are_rejected_despite_enough_total_seats() {
        let seats = [
            seat(1, "C"),
            seat(2, "C"),
            seat(3, "C"),
            seat(6, "C"),
            seat(7, "C"),
            seat(8, "C"),
        ];
        let groups = [
            Group { order: 1, count: 2 },
            Group { order: 2, count: 2 },
            Group { order: 3, count: 2 },
        ];
        assert!(allocate(&seats, &groups).is_none());
    }
}
