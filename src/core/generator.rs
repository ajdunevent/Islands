use super::grid::{Puzzle, SIZES};
use super::rng::Rng;
use super::solver::solve;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Bumped whenever a change alters which puzzle a seed produces.
pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Seed {
    pub version: u32,
    pub n: usize,
    pub value: u64,
}

impl Seed {
    pub fn new(n: usize, value: u64) -> Self {
        Self {
            version: VERSION,
            n,
            value,
        }
    }
}

impl fmt::Display for Seed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}-{}-{:016x}", self.version, self.n, self.value)
    }
}

impl FromStr for Seed {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        let mut parts = s.trim().split('-');
        let version: u32 = parts.next().ok_or(())?.parse().map_err(|_| ())?;
        let n: usize = parts.next().ok_or(())?.parse().map_err(|_| ())?;
        let hex = parts.next().ok_or(())?;
        if parts.next().is_some() || hex.is_empty() || hex.len() > 16 {
            return Err(());
        }
        let value = u64::from_str_radix(hex, 16).map_err(|_| ())?;
        if version != VERSION || !SIZES.contains(&n) {
            return Err(());
        }
        Ok(Self { version, n, value })
    }
}

impl Serialize for Seed {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Seed {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse()
            .map_err(|_| serde::de::Error::custom("invalid seed"))
    }
}

fn placement(n: usize, rng: &mut Rng) -> Vec<usize> {
    fn rec(n: usize, rng: &mut Rng, cols: &mut Vec<usize>) -> bool {
        if cols.len() == n {
            return true;
        }
        let mut order: Vec<usize> = (0..n).collect();
        rng.shuffle(&mut order);
        for c in order {
            if cols.contains(&c) || cols.last().is_some_and(|&p| p.abs_diff(c) <= 1) {
                continue;
            }
            cols.push(c);
            if rec(n, rng, cols) {
                return true;
            }
            cols.pop();
        }
        false
    }
    let mut cols = Vec::with_capacity(n);
    assert!(rec(n, rng, &mut cols));
    cols
}

fn orthogonal(n: usize, i: usize) -> impl Iterator<Item = usize> {
    let (r, c) = (i / n, i % n);
    [(0isize, 1isize), (1, 0), (0, -1), (-1, 0)]
        .into_iter()
        .filter_map(move |(dr, dc)| {
            let (rr, cc) = (r as isize + dr, c as isize + dc);
            (rr >= 0 && cc >= 0 && (rr as usize) < n && (cc as usize) < n)
                .then(|| rr as usize * n + cc as usize)
        })
}

fn grow(n: usize, cols: &[usize], rng: &mut Rng) -> Vec<u8> {
    const NONE: u8 = u8::MAX;
    let mut islands = vec![NONE; n * n];
    let mut frontier = Vec::new();
    for (r, &c) in cols.iter().enumerate() {
        islands[r * n + c] = r as u8;
        frontier.push(r * n + c);
    }
    while !frontier.is_empty() {
        let k = rng.below(frontier.len());
        let i = frontier[k];
        let free: Vec<usize> = orthogonal(n, i).filter(|&j| islands[j] == NONE).collect();
        if free.is_empty() {
            frontier.swap_remove(k);
            continue;
        }
        let j = free[rng.below(free.len())];
        islands[j] = islands[i];
        frontier.push(j);
    }
    islands
}

fn connected(n: usize, islands: &[u8], g: u8) -> bool {
    let members: Vec<usize> = (0..n * n).filter(|&i| islands[i] == g).collect();
    let Some(&start) = members.first() else {
        return false;
    };
    let mut seen = vec![false; n * n];
    let mut stack = vec![start];
    seen[start] = true;
    let mut count = 1;
    while let Some(i) = stack.pop() {
        for j in orthogonal(n, i) {
            if !seen[j] && islands[j] == g {
                seen[j] = true;
                count += 1;
                stack.push(j);
            }
        }
    }
    count == members.len()
}

fn score(p: &Puzzle) -> Option<usize> {
    match solve(p) {
        Ok(_) => None,
        Err(k) => Some(k.known()),
    }
}

pub struct Generated {
    pub puzzle: Puzzle,
    pub solution: Vec<usize>,
}

pub fn generate(seed: Seed) -> Generated {
    let n = seed.n;
    let mut rng = Rng::new(seed.value ^ ((n as u64) << 56));
    loop {
        let cols = placement(n, &mut rng);
        let anchors: Vec<usize> = cols.iter().enumerate().map(|(r, &c)| r * n + c).collect();
        let mut puzzle = Puzzle {
            n,
            islands: grow(n, &cols, &mut rng),
        };
        let mut best = score(&puzzle);
        for _ in 0..n * n * 12 {
            let Some(current) = best else { break };
            let i = rng.below(n * n);
            if anchors.contains(&i) {
                continue;
            }
            let from = puzzle.islands[i];
            let options: Vec<u8> = orthogonal(n, i)
                .map(|j| puzzle.islands[j])
                .filter(|&g| g != from)
                .collect();
            if options.is_empty() {
                continue;
            }
            let to = options[rng.below(options.len())];
            puzzle.islands[i] = to;
            if !connected(n, &puzzle.islands, from) {
                puzzle.islands[i] = from;
                continue;
            }
            let s = score(&puzzle);
            if s.is_none_or(|v| v >= current) {
                best = s;
            } else {
                puzzle.islands[i] = from;
            }
        }
        if best.is_some() || !acceptable(&puzzle) {
            continue;
        }
        let mut solution = anchors;
        solution.sort_unstable();
        return Generated { puzzle, solution };
    }
}

fn acceptable(p: &Puzzle) -> bool {
    (0..p.n as u8)
        .filter(|&g| p.islands.iter().filter(|&&x| x == g).count() == 1)
        .count()
        <= 1
}
