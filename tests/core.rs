use islands::core::canon;
use islands::core::game::{Game, Hint};
use islands::core::generator::{Seed, generate};
use islands::core::grid::{Mark, SIZES};
use islands::core::rules::{check, is_solved};
use islands::core::solver::{count_solutions, solve};

#[test]
fn generated_puzzles_have_one_solution_found_by_deduction() {
    for n in SIZES {
        for v in 0..12u64 {
            let g = generate(Seed::new(n, v));
            assert_eq!(count_solutions(&g.puzzle, 2), 1, "{n} {v}");
            assert_eq!(solve(&g.puzzle).ok(), Some(g.solution.clone()), "{n} {v}");
            let mut sizes = vec![0; n];
            for &k in &g.puzzle.islands {
                sizes[k as usize] += 1;
            }
            assert!(sizes.iter().all(|&s| s > 0));
        }
    }
}

#[test]
fn seeds_round_trip_and_repeat() {
    let s = Seed::new(7, 0xdead_beef);
    assert_eq!(s.to_string().parse::<Seed>(), Ok(s));
    assert!("1-5-00".parse::<Seed>().is_err());
    assert_eq!(generate(s).puzzle, generate(s).puzzle);
}

#[test]
fn key_ignores_symmetry() {
    let p = generate(Seed::new(8, 3)).puzzle;
    for t in 0..8 {
        assert_eq!(canon::key(&p), canon::key(&p.transformed(t)));
    }
}

#[test]
fn hints_finish_the_puzzle() {
    for n in SIZES {
        let mut g = Game::new(Seed::new(n, 11));
        for _ in 0..n * n * 2 {
            if g.is_solved() {
                break;
            }
            match g.hint().expect("a hint") {
                Hint::Step(s) => {
                    let m = if s.tortoise {
                        Mark::Tortoise
                    } else {
                        Mark::Twigs
                    };
                    assert!(!s.explain().is_empty());
                    g.set(s.cell, m);
                }
                _ => panic!("no mistakes were made"),
            }
        }
        assert!(g.is_solved(), "{n}");
    }
}

#[test]
fn mistakes_are_flagged_first() {
    let mut g = Game::new(Seed::new(6, 5));
    let wrong = (0..36).find(|i| !g.solution.contains(i)).unwrap();
    g.set(wrong, Mark::Tortoise);
    assert!(matches!(g.hint(), Some(Hint::WrongTortoise(i)) if i == wrong));
    g.set(wrong, Mark::Empty);
    g.set(g.solution[0], Mark::Twigs);
    assert!(matches!(g.hint(), Some(Hint::WrongTwigs(_))));
}

#[test]
fn rules_catch_each_conflict() {
    let g = generate(Seed::new(6, 1));
    let p = &g.puzzle;
    let mut b = vec![Mark::Empty; 36];
    b[0] = Mark::Tortoise;
    b[2] = Mark::Tortoise;
    assert!(check(p, &b).iter().any(|v| v.message().contains("row")));
    let mut b = vec![Mark::Empty; 36];
    b[0] = Mark::Tortoise;
    b[7] = Mark::Tortoise;
    assert!(
        check(p, &b)
            .iter()
            .any(|v| v.message().contains("neighboring"))
    );
    let mut b = vec![Mark::Empty; 36];
    for &i in &g.solution {
        b[i] = Mark::Tortoise;
    }
    assert!(is_solved(p, &b));
}

#[test]
fn automatic_twigs_follow_the_tortoises() {
    let mut g = Game::new(Seed::new(6, 9));
    let t = g.solution[0];
    g.set(t, Mark::Tortoise);
    let shown = g.display(true);
    let p = &g.puzzle;
    for (i, m) in shown.iter().enumerate() {
        let (rt, ct) = p.row_col(t);
        let (ri, ci) = p.row_col(i);
        let ruled =
            i != t && (rt == ri || ct == ci || p.island(i) == p.island(t) || p.touching(i, t));
        assert_eq!(*m == Mark::Twigs, ruled, "{i}");
    }
    assert_eq!(g.display(false), g.board);
    let auto = (0..36).find(|&i| shown[i] == Mark::Twigs).unwrap();
    assert!(g.cycle(auto, false, true));
    assert_eq!(g.board[auto], Mark::Tortoise);
    g.undo();
    g.set(t, Mark::Empty);
    assert!(g.display(true).iter().all(|&m| m == Mark::Empty));
}

#[test]
fn twigged_units_need_a_tortoise() {
    let mut g = Game::new(Seed::new(6, 3));
    for c in 1..6 {
        g.set(6 + c, Mark::Twigs);
    }
    let empty_row = |g: &Game, auto| {
        g.violations(auto)
            .iter()
            .any(|v| v.message() == "Every row needs a tortoise.")
    };
    assert!(!empty_row(&g, true));
    g.set(0, Mark::Tortoise);
    assert!(empty_row(&g, true));
    assert!(!empty_row(&g, false));
}
