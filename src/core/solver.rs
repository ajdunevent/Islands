use super::grid::{Board, Mark, Puzzle, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Open,
    Tortoise,
    Ruled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Knowledge {
    pub cells: Vec<Known>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    Only(Unit),
    Blocks(Unit),
    Confined {
        islands: Vec<u8>,
        lines: Vec<usize>,
        cols: bool,
    },
    Claimed {
        lines: Vec<usize>,
        islands: Vec<u8>,
        cols: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub cell: usize,
    pub tortoise: bool,
    pub reason: Reason,
}

const NUMBERS: [&str; 10] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];

fn list(items: &[usize]) -> String {
    let v: Vec<String> = items.iter().map(|i| (i + 1).to_string()).collect();
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        2 => format!("{} and {}", v[0], v[1]),
        k => format!("{}, and {}", v[..k - 1].join(", "), v[k - 1]),
    }
}

fn lines_name(lines: &[usize], cols: bool) -> String {
    let word = match (cols, lines.len() == 1) {
        (false, true) => "row",
        (false, false) => "rows",
        (true, true) => "column",
        (true, false) => "columns",
    };
    format!("{word} {}", list(lines))
}

impl Step {
    pub fn explain(&self) -> String {
        const TWIGS: &str = "This block gets twigs.";
        match &self.reason {
            Reason::Only(u) => {
                let place = match u {
                    Unit::Row(r) => format!("in row {}", r + 1),
                    Unit::Col(c) => format!("in column {}", c + 1),
                    Unit::Island(_) => "on its island".to_string(),
                };
                format!("This is the last open block {place}, so a tortoise goes here.")
            }
            Reason::Blocks(u) => {
                let place = match u {
                    Unit::Row(r) => format!("in row {}", r + 1),
                    Unit::Col(c) => format!("in column {}", c + 1),
                    Unit::Island(_) => "on another island".to_string(),
                };
                format!("A tortoise here would leave no open block {place}. {TWIGS}")
            }
            Reason::Confined {
                islands,
                lines,
                cols,
            } => {
                let name = lines_name(lines, *cols);
                if islands.len() == 1 {
                    format!(
                        "Every open block of one island is in {name}, so that island’s tortoise takes {name}. {TWIGS}"
                    )
                } else {
                    format!(
                        "The open blocks of {} islands all lie in {name}, so those islands’ tortoises take {name}. {TWIGS}",
                        NUMBERS[islands.len()]
                    )
                }
            }
            Reason::Claimed {
                lines,
                islands,
                cols,
            } => {
                let name = lines_name(lines, *cols);
                if islands.len() == 1 {
                    format!(
                        "Every open block in {name} is on this block’s island, so the island’s tortoise is in {name}. {TWIGS}"
                    )
                } else {
                    format!(
                        "Every open block in {name} is on one of {} islands, this block’s among them, so those islands’ tortoises are in {name}. {TWIGS}",
                        NUMBERS[islands.len()]
                    )
                }
            }
        }
    }
}

type Bits = u128;

fn bit(i: usize) -> Bits {
    1 << i
}

pub struct Masks {
    rows: Vec<Bits>,
    cols: Vec<Bits>,
    islands: Vec<Bits>,
    attack: Vec<Bits>,
}

impl Masks {
    pub fn new(p: &Puzzle) -> Self {
        let n = p.n;
        let mut rows = vec![0; n];
        let mut cols = vec![0; n];
        let mut islands = vec![0; n];
        for i in 0..p.cells() {
            let (r, c) = p.row_col(i);
            rows[r] |= bit(i);
            cols[c] |= bit(i);
            islands[p.island(i) as usize] |= bit(i);
        }
        let attack = (0..p.cells())
            .map(|i| {
                let (r, c) = p.row_col(i);
                let near = p.neighbors(i).fold(0, |m, j| m | bit(j));
                rows[r] | cols[c] | islands[p.island(i) as usize] | near
            })
            .collect();
        Self {
            rows,
            cols,
            islands,
            attack,
        }
    }

    fn unit(&self, u: Unit) -> Bits {
        match u {
            Unit::Row(r) => self.rows[r],
            Unit::Col(c) => self.cols[c],
            Unit::Island(g) => self.islands[g as usize],
        }
    }
}

impl Knowledge {
    fn bits(&self) -> (Bits, Bits) {
        self.cells
            .iter()
            .enumerate()
            .fold((0, 0), |(open, tort), (i, k)| match k {
                Known::Open => (open | bit(i), tort),
                Known::Tortoise => (open, tort | bit(i)),
                Known::Ruled => (open, tort),
            })
    }
}

impl Knowledge {
    pub fn new(p: &Puzzle) -> Self {
        Self {
            cells: vec![Known::Open; p.cells()],
        }
    }

    pub fn from_board(p: &Puzzle, board: &Board) -> Self {
        let mut k = Self::new(p);
        for (i, m) in board.iter().enumerate() {
            if *m == Mark::Twigs {
                k.cells[i] = Known::Ruled;
            }
        }
        for (i, m) in board.iter().enumerate() {
            if *m == Mark::Tortoise {
                k.place(p, i);
            }
        }
        k
    }

    pub fn place(&mut self, p: &Puzzle, i: usize) {
        let (r, c) = p.row_col(i);
        let island = p.island(i);
        for j in 0..p.cells() {
            let (rr, cc) = p.row_col(j);
            if j != i
                && self.cells[j] == Known::Open
                && (rr == r || cc == c || p.island(j) == island || p.touching(i, j))
            {
                self.cells[j] = Known::Ruled;
            }
        }
        self.cells[i] = Known::Tortoise;
    }

    pub fn apply(&mut self, p: &Puzzle, s: &Step) {
        if s.tortoise {
            self.place(p, s.cell);
        } else {
            self.cells[s.cell] = Known::Ruled;
        }
    }

    pub fn known(&self) -> usize {
        self.cells.iter().filter(|&&k| k != Known::Open).count()
    }

    pub fn tortoises(&self) -> usize {
        self.cells.iter().filter(|&&k| k == Known::Tortoise).count()
    }
}

fn subset_steps(
    p: &Puzzle,
    m: &Masks,
    open: Bits,
    tort: Bits,
    size: impl Fn(usize) -> bool,
) -> Option<Step> {
    let n = p.n;
    let first = |set: Bits| (set != 0).then(|| set.trailing_zeros() as usize);
    let open_islands: Vec<u8> = (0..n as u8)
        .filter(|&g| m.islands[g as usize] & tort == 0)
        .collect();
    for cols in [false, true] {
        let lines = if cols { &m.cols } else { &m.rows };
        let open_lines: Vec<usize> = (0..n).filter(|&l| lines[l] & tort == 0).collect();
        let line_set = |ls: &[usize]| ls.iter().fold(0, |a, &l| a | lines[l]);
        let island_set = |gs: &[u8]| gs.iter().fold(0, |a, &g| a | m.islands[g as usize]);
        for mask in 1u32..(1 << open_islands.len()) {
            let k = mask.count_ones() as usize;
            if !size(k) || k == open_islands.len() {
                continue;
            }
            let islands: Vec<u8> = (0..open_islands.len())
                .filter(|b| mask >> b & 1 == 1)
                .map(|b| open_islands[b])
                .collect();
            let cells = island_set(&islands) & open;
            let ls: Vec<usize> = (0..n).filter(|&l| lines[l] & cells != 0).collect();
            if ls.len() != k {
                continue;
            }
            if let Some(cell) = first(line_set(&ls) & open & !island_set(&islands)) {
                return Some(Step {
                    cell,
                    tortoise: false,
                    reason: Reason::Confined {
                        islands,
                        lines: ls,
                        cols,
                    },
                });
            }
        }
        for mask in 1u32..(1 << open_lines.len()) {
            let k = mask.count_ones() as usize;
            if !size(k) || k == open_lines.len() {
                continue;
            }
            let ls: Vec<usize> = (0..open_lines.len())
                .filter(|b| mask >> b & 1 == 1)
                .map(|b| open_lines[b])
                .collect();
            let cells = line_set(&ls) & open;
            let islands: Vec<u8> = (0..n as u8)
                .filter(|&g| m.islands[g as usize] & cells != 0)
                .collect();
            if islands.len() != k {
                continue;
            }
            if let Some(cell) = first(island_set(&islands) & open & !line_set(&ls)) {
                return Some(Step {
                    cell,
                    tortoise: false,
                    reason: Reason::Claimed {
                        lines: ls,
                        islands,
                        cols,
                    },
                });
            }
        }
    }
    None
}

pub fn next_step(p: &Puzzle, k: &Knowledge) -> Option<Step> {
    next_with(p, &Masks::new(p), k)
}

fn next_with(p: &Puzzle, m: &Masks, k: &Knowledge) -> Option<Step> {
    let (open, tort) = k.bits();
    let units = p.units();
    let pending: Vec<(Unit, Bits)> = units
        .iter()
        .map(|&u| (u, m.unit(u)))
        .filter(|&(_, set)| set & tort == 0)
        .collect();
    if pending.iter().any(|&(_, set)| set & open == 0) {
        return None;
    }
    for &(u, set) in &pending {
        let o = set & open;
        if o.count_ones() == 1 {
            return Some(Step {
                cell: o.trailing_zeros() as usize,
                tortoise: true,
                reason: Reason::Only(u),
            });
        }
    }
    if let Some(s) = subset_steps(p, m, open, tort, |k| k == 1) {
        return Some(s);
    }
    for cell in 0..p.cells() {
        if open & bit(cell) == 0 {
            continue;
        }
        let after = open & !m.attack[cell] & !bit(cell);
        let blocked = pending
            .iter()
            .find(|&&(_, set)| set & bit(cell) == 0 && set & after == 0);
        if let Some(&(u, _)) = blocked {
            return Some(Step {
                cell,
                tortoise: false,
                reason: Reason::Blocks(u),
            });
        }
    }
    subset_steps(p, m, open, tort, |k| k > 1)
}

/// Err holds the knowledge reached when deduction gets stuck.
pub fn solve(p: &Puzzle) -> Result<Vec<usize>, Knowledge> {
    let masks = Masks::new(p);
    let mut k = Knowledge::new(p);
    loop {
        if k.tortoises() == p.n {
            let mut out: Vec<usize> = (0..p.cells())
                .filter(|&i| k.cells[i] == Known::Tortoise)
                .collect();
            out.sort_unstable();
            return Ok(out);
        }
        match next_with(p, &masks, &k) {
            Some(s) => k.apply(p, &s),
            None => return Err(k),
        }
    }
}

pub fn count_solutions(p: &Puzzle, limit: usize) -> usize {
    fn rec(
        p: &Puzzle,
        r: usize,
        cols: &mut Vec<usize>,
        used: &mut Vec<bool>,
        limit: usize,
    ) -> usize {
        if r == p.n {
            return 1;
        }
        let mut total = 0;
        for c in 0..p.n {
            let g = p.island(p.index(r, c)) as usize;
            if cols.contains(&c) || used[g] || cols.last().is_some_and(|&pc| pc.abs_diff(c) <= 1) {
                continue;
            }
            cols.push(c);
            used[g] = true;
            total += rec(p, r + 1, cols, used, limit - total);
            cols.pop();
            used[g] = false;
            if total >= limit {
                break;
            }
        }
        total
    }
    rec(p, 0, &mut Vec::new(), &mut vec![false; p.n], limit)
}
