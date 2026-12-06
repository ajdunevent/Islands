use super::canon;
use super::generator::{Seed, generate};
use super::grid::{Board, Mark, Puzzle};
use super::rules::{self, Violation};
use super::solver::{Knowledge, Step, next_step};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub cell: usize,
    pub before: Mark,
    pub after: Mark,
}

pub enum Hint {
    WrongTortoise(usize),
    WrongTwigs(usize),
    Step(Step),
}

impl Hint {
    pub fn cell(&self) -> usize {
        match self {
            Hint::WrongTortoise(i) | Hint::WrongTwigs(i) => *i,
            Hint::Step(s) => s.cell,
        }
    }

    pub fn explain(&self) -> String {
        match self {
            Hint::WrongTortoise(_) => "This tortoise is in the wrong place.".to_string(),
            Hint::WrongTwigs(_) => "This block needs a tortoise, not twigs.".to_string(),
            Hint::Step(s) => s.explain(),
        }
    }
}

pub struct Game {
    pub seed: Seed,
    pub puzzle: Puzzle,
    pub solution: Vec<usize>,
    pub board: Board,
    pub key: String,
    pub hints: u32,
    hinted: Vec<usize>,
    undo: Vec<Change>,
    redo: Vec<Change>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedGame {
    pub seed: Seed,
    pub board: Vec<Mark>,
    pub undo: Vec<Change>,
    pub redo: Vec<Change>,
    pub hints: u32,
    #[serde(default)]
    pub hinted: Vec<usize>,
    pub elapsed_ms: u64,
}

impl Game {
    pub fn new(seed: Seed) -> Self {
        let g = generate(seed);
        let key = canon::key(&g.puzzle);
        Self {
            seed,
            board: vec![Mark::Empty; g.puzzle.cells()],
            puzzle: g.puzzle,
            solution: g.solution,
            key,
            hints: 0,
            hinted: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn restore(saved: &SavedGame) -> Option<Self> {
        let mut g = Self::new(saved.seed);
        let cells = g.puzzle.cells();
        let fits = |c: &Change| c.cell < cells;
        if saved.board.len() != cells || !saved.undo.iter().chain(&saved.redo).all(fits) {
            return None;
        }
        g.board = saved.board.clone();
        g.undo = saved.undo.clone();
        g.redo = saved.redo.clone();
        g.hinted = saved.hinted.clone();
        g.hints = saved.hints.max(g.hinted.len() as u32);
        Some(g)
    }

    pub fn save(&self, elapsed_ms: u64) -> SavedGame {
        SavedGame {
            seed: self.seed,
            board: self.board.clone(),
            undo: self.undo.clone(),
            redo: self.redo.clone(),
            hints: self.hints,
            hinted: self.hinted.clone(),
            elapsed_ms,
        }
    }

    pub fn set(&mut self, cell: usize, after: Mark) -> bool {
        let before = self.board[cell];
        if before == after {
            return false;
        }
        self.board[cell] = after;
        self.undo.push(Change {
            cell,
            before,
            after,
        });
        self.redo.clear();
        true
    }

    pub fn display(&self, auto: bool) -> Board {
        let p = &self.puzzle;
        let torts: Vec<usize> = (0..p.cells())
            .filter(|&i| self.board[i] == Mark::Tortoise)
            .collect();
        (0..p.cells())
            .map(|i| match self.board[i] {
                Mark::Empty if auto && torts.iter().any(|&t| self.rules_out(t, i)) => Mark::Twigs,
                m => m,
            })
            .collect()
    }

    fn rules_out(&self, t: usize, i: usize) -> bool {
        let p = &self.puzzle;
        let ((rt, ct), (ri, ci)) = (p.row_col(t), p.row_col(i));
        t != i && (rt == ri || ct == ci || p.island(t) == p.island(i) || p.touching(t, i))
    }

    pub fn cycle(&mut self, cell: usize, backward: bool, auto: bool) -> bool {
        if self.board[cell] == Mark::Empty && self.display(auto)[cell] == Mark::Twigs {
            return self.set(cell, Mark::Tortoise);
        }
        let next = match (self.board[cell], backward) {
            (Mark::Empty, false) | (Mark::Tortoise, true) => Mark::Twigs,
            (Mark::Twigs, false) | (Mark::Empty, true) => Mark::Tortoise,
            (Mark::Tortoise, false) | (Mark::Twigs, true) => Mark::Empty,
        };
        self.set(cell, next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> Option<usize> {
        let c = self.undo.pop()?;
        self.board[c.cell] = c.before;
        self.redo.push(c);
        Some(c.cell)
    }

    pub fn redo(&mut self) -> Option<usize> {
        let c = self.redo.pop()?;
        self.board[c.cell] = c.after;
        self.undo.push(c);
        Some(c.cell)
    }

    pub fn restart(&mut self) -> bool {
        let any = self.can_undo();
        while self.undo().is_some() {}
        any
    }

    pub fn violations(&self, auto: bool) -> Vec<Violation> {
        rules::check(&self.puzzle, &self.display(auto))
    }

    pub fn is_solved(&self) -> bool {
        rules::is_solved(&self.puzzle, &self.board)
    }

    pub fn note_hint(&mut self, cell: usize) {
        if !self.hinted.contains(&cell) {
            self.hinted.push(cell);
            self.hints += 1;
        }
    }

    pub fn hint(&self) -> Option<Hint> {
        let cells = self.puzzle.cells();
        if let Some(i) =
            (0..cells).find(|&i| self.board[i] == Mark::Tortoise && !self.solution.contains(&i))
        {
            return Some(Hint::WrongTortoise(i));
        }
        if let Some(i) =
            (0..cells).find(|&i| self.board[i] == Mark::Twigs && self.solution.contains(&i))
        {
            return Some(Hint::WrongTwigs(i));
        }
        let k = Knowledge::from_board(&self.puzzle, &self.board);
        next_step(&self.puzzle, &k).map(Hint::Step)
    }
}
