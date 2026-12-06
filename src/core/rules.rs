use super::grid::{Board, Mark, Puzzle, Unit};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Broken {
    Shared(Unit),
    Touching(usize, usize),
    Empty(Unit),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub broken: Broken,
    pub cells: Vec<usize>,
}

impl Violation {
    pub fn message(&self) -> &'static str {
        match self.broken {
            Broken::Shared(Unit::Row(_)) => "Tortoises cannot share a row.",
            Broken::Shared(Unit::Col(_)) => "Tortoises cannot share a column.",
            Broken::Shared(Unit::Island(_)) => "Tortoises cannot share an island.",
            Broken::Touching(..) => "Tortoises cannot occupy neighboring blocks.",
            Broken::Empty(Unit::Row(_)) => "Every row needs a tortoise.",
            Broken::Empty(Unit::Col(_)) => "Every column needs a tortoise.",
            Broken::Empty(Unit::Island(_)) => "Every island needs a tortoise.",
        }
    }
}

pub fn check(p: &Puzzle, board: &Board) -> Vec<Violation> {
    let mut out = Vec::new();
    for u in p.units() {
        let cells = p.unit_cells(u);
        if cells
            .iter()
            .filter(|&&i| board[i] == Mark::Tortoise)
            .count()
            > 1
        {
            out.push(Violation {
                broken: Broken::Shared(u),
                cells,
            });
        }
    }
    let torts: Vec<usize> = (0..p.cells())
        .filter(|&i| board[i] == Mark::Tortoise)
        .collect();
    for (k, &a) in torts.iter().enumerate() {
        for &b in &torts[k + 1..] {
            if p.touching(a, b) {
                out.push(Violation {
                    broken: Broken::Touching(a, b),
                    cells: vec![a, b],
                });
            }
        }
    }
    for u in p.units() {
        let cells = p.unit_cells(u);
        if cells.iter().all(|&i| board[i] == Mark::Twigs) {
            out.push(Violation {
                broken: Broken::Empty(u),
                cells,
            });
        }
    }
    out
}

pub fn is_solved(p: &Puzzle, board: &Board) -> bool {
    board.iter().filter(|&&m| m == Mark::Tortoise).count() == p.n && check(p, board).is_empty()
}
