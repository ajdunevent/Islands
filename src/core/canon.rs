use super::grid::Puzzle;

pub fn key(p: &Puzzle) -> String {
    (0..8)
        .map(|t| {
            let q = p.transformed(t);
            let mut map = [u8::MAX; 16];
            let mut next = 0u8;
            let mut s = format!("{}:", p.n);
            for &g in &q.islands {
                let slot = &mut map[g as usize];
                if *slot == u8::MAX {
                    *slot = next;
                    next += 1;
                }
                s.push(char::from(b'a' + *slot));
            }
            s
        })
        .min()
        .unwrap()
}
