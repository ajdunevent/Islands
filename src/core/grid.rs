use serde::{Deserialize, Serialize};

pub const SIZES: [usize; 4] = [6, 7, 8, 9];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mark {
    #[default]
    Empty,
    Twigs,
    Tortoise,
}

pub type Board = Vec<Mark>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Puzzle {
    pub n: usize,
    pub islands: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    Row(usize),
    Col(usize),
    Island(u8),
}

impl Puzzle {
    pub fn cells(&self) -> usize {
        self.n * self.n
    }

    pub fn row_col(&self, i: usize) -> (usize, usize) {
        (i / self.n, i % self.n)
    }

    pub fn index(&self, r: usize, c: usize) -> usize {
        r * self.n + c
    }

    pub fn island(&self, i: usize) -> u8 {
        self.islands[i]
    }

    pub fn neighbors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (r, c) = self.row_col(i);
        let n = self.n as isize;
        (-1isize..=1)
            .flat_map(move |dr| (-1isize..=1).map(move |dc| (dr, dc)))
            .filter(|&d| d != (0, 0))
            .filter_map(move |(dr, dc)| {
                let (rr, cc) = (r as isize + dr, c as isize + dc);
                ((0..n).contains(&rr) && (0..n).contains(&cc))
                    .then(|| self.index(rr as usize, cc as usize))
            })
    }

    pub fn touching(&self, a: usize, b: usize) -> bool {
        let (ra, ca) = self.row_col(a);
        let (rb, cb) = self.row_col(b);
        a != b && ra.abs_diff(rb) <= 1 && ca.abs_diff(cb) <= 1
    }

    pub fn units(&self) -> Vec<Unit> {
        (0..self.n)
            .map(Unit::Row)
            .chain((0..self.n).map(Unit::Col))
            .chain((0..self.n as u8).map(Unit::Island))
            .collect()
    }

    pub fn unit_cells(&self, u: Unit) -> Vec<usize> {
        match u {
            Unit::Row(r) => (0..self.n).map(|c| self.index(r, c)).collect(),
            Unit::Col(c) => (0..self.n).map(|r| self.index(r, c)).collect(),
            Unit::Island(k) => (0..self.cells())
                .filter(|&i| self.islands[i] == k)
                .collect(),
        }
    }

    pub fn contains(&self, u: Unit, i: usize) -> bool {
        let (r, c) = self.row_col(i);
        match u {
            Unit::Row(x) => r == x,
            Unit::Col(x) => c == x,
            Unit::Island(k) => self.islands[i] == k,
        }
    }

    pub fn transformed(&self, t: u8) -> Puzzle {
        let n = self.n;
        let mut islands = vec![0; n * n];
        for r in 0..n {
            for c in 0..n {
                let (mut rr, mut cc) = (r, c);
                if t & 1 == 1 {
                    cc = n - 1 - cc;
                }
                if t & 2 == 2 {
                    rr = n - 1 - rr;
                }
                if t & 4 == 4 {
                    std::mem::swap(&mut rr, &mut cc);
                }
                islands[rr * n + cc] = self.islands[r * n + c];
            }
        }
        Puzzle { n, islands }
    }
}
