use gtk::cairo::{Context, LineCap, LineJoin, LinearGradient, Operator, SolidPattern};
use islands::core::grid::Mark;
use islands::core::rng::Rng;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub const PAD: f64 = 0.16;
const FRAME: f64 = 0.12;
const GX: f64 = 0.1;
const GY: f64 = 0.32;
const SIDE: f64 = GY;
const BAND: f64 = 0.065;
const RAD: f64 = 0.06;
const EPS: f64 = 0.003;
const PX: f64 = 0.006;

pub fn extent(n: usize) -> (f64, f64) {
    let w = n as f64 + 2.0 * PAD;
    (w, w + SIDE)
}

fn rgb(hex: u32) -> (f64, f64, f64) {
    (
        f64::from(hex >> 16 & 0xff) / 255.0,
        f64::from(hex >> 8 & 0xff) / 255.0,
        f64::from(hex & 0xff) / 255.0,
    )
}

fn set(cr: &Context, hex: u32, a: f64) {
    let (r, g, b) = rgb(hex);
    cr.set_source_rgba(r, g, b, a);
}

fn fill(cr: &Context) {
    let _ = cr.fill();
}

fn stroke(cr: &Context) {
    let _ = cr.stroke();
}

#[derive(Clone, Copy)]
pub struct Palette {
    g0: u32,
    g1: u32,
    band: u32,
    tuft: u32,
    seam: (u32, f64),
}

pub const GREEN: Palette = Palette {
    g0: 0x8be38f,
    g1: 0x5cc46a,
    band: 0x46a656,
    tuft: 0x2f9e4a,
    seam: (0x0d401a, 0.14),
};
pub const SANDY: Palette = Palette {
    g0: 0xefe0a0,
    g1: 0xd8c27a,
    band: 0xbba45e,
    tuft: 0xa68f4a,
    seam: (0x59471a, 0.16),
};
pub const LUSH: Palette = Palette {
    g0: 0x62c96d,
    g1: 0x3fa850,
    band: 0x2f8a3d,
    tuft: 0x1e7433,
    seam: (0x052e0f, 0.18),
};
pub const DRY_LUSH: Palette = Palette {
    g0: 0xddc57e,
    g1: 0xc4a65a,
    band: 0xa48a45,
    tuft: 0x8a7238,
    seam: (0x4d380f, 0.2),
};

struct Draw {
    rng: Rng,
}

impl Draw {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
        }
    }

    fn f(&mut self) -> f64 {
        (self.rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn u(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
}

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

struct Front {
    x: f64,
    top: f64,
    w: f64,
    rough_l: f64,
    rough_r: f64,
}

pub struct Geo {
    pub n: usize,
    islands: Vec<u8>,
    pieces: Vec<Rect>,
    fronts: Vec<Front>,
    tops: Vec<(f64, f64, f64)>,
    sides: Vec<(f64, f64, f64, f64)>,
    concave: Vec<(f64, f64, f64, f64)>,
    top_convex: Vec<(f64, f64, f64)>,
    front_convex: Vec<(f64, f64, f64)>,
    tufts: Vec<(f64, f64)>,
    seed: u64,
}

fn subtract(spans: Vec<(f64, f64)>, lo2: f64, hi2: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for (a, b) in spans {
        let (lo, hi) = (a.max(lo2), b.min(hi2));
        if lo >= hi {
            out.push((a, b));
            continue;
        }
        if a < lo {
            out.push((a, lo));
        }
        if hi < b {
            out.push((hi, b));
        }
    }
    out
}

impl Geo {
    pub fn new(n: usize, islands: &[u8], seed: u64) -> Self {
        let mut g = Geo {
            n,
            islands: islands.to_vec(),
            pieces: Vec::new(),
            fronts: Vec::new(),
            tops: Vec::new(),
            sides: Vec::new(),
            concave: Vec::new(),
            top_convex: Vec::new(),
            front_convex: Vec::new(),
            tufts: Vec::new(),
            seed,
        };
        let mut by_island: Vec<Vec<Rect>> = vec![Vec::new(); n];
        for r in 0..n {
            for c in 0..n {
                let ps = g.cell_pieces(r, c);
                by_island[g.islands[r * n + c] as usize].extend(ps.iter().copied());
                g.pieces.extend(ps);
            }
        }
        let mut fronts = Vec::new();
        for ps in &by_island {
            for p in ps {
                let bottom = p.y + p.h;
                let mut spans = vec![(p.x, p.x + p.w)];
                let mut top = vec![(p.x, p.x + p.w)];
                for q in ps {
                    if q.y <= bottom + EPS && q.y + q.h > bottom + EPS {
                        spans = subtract(spans, q.x, q.x + q.w);
                    }
                    if q.y + q.h >= p.y - EPS && q.y < p.y - EPS {
                        top = subtract(top, q.x, q.x + q.w);
                    }
                }
                fronts.extend(
                    spans
                        .into_iter()
                        .filter(|(a, b)| b - a > PX)
                        .map(|(a, b)| (a, bottom, b - a)),
                );
                g.tops.extend(
                    top.into_iter()
                        .filter(|(a, b)| b - a > PX)
                        .map(|(a, b)| (a, p.y, b - a)),
                );
                for (edge, d) in [(p.x, -1.0), (p.x + p.w, 1.0)] {
                    let mut spans = vec![(p.y, p.y + p.h)];
                    for q in ps {
                        let touches = if d > 0.0 {
                            q.x <= edge + EPS && q.x + q.w > edge + EPS
                        } else {
                            q.x + q.w >= edge - EPS && q.x < edge - EPS
                        };
                        if touches {
                            spans = subtract(spans, q.y, q.y + q.h);
                        }
                    }
                    g.sides.extend(
                        spans
                            .into_iter()
                            .filter(|(a, b)| b - a > 0.2)
                            .map(|(a, b)| (edge, a, b - a, d)),
                    );
                }
            }
        }
        fronts.sort_by(|a, b| {
            (a.1 * 100.0)
                .round()
                .total_cmp(&(b.1 * 100.0).round())
                .then(a.0.total_cmp(&b.0))
        });
        let mut merged: Vec<(f64, f64, f64)> = Vec::new();
        for f in fronts {
            if let Some(m) = merged.last_mut()
                && (m.1 - f.1).abs() < EPS
                && f.0 <= m.0 + m.2 + EPS
            {
                m.2 = (m.0 + m.2).max(f.0 + f.2) - m.0;
                continue;
            }
            merged.push(f);
        }
        for (x, top, w) in merged {
            let mid = top + SIDE * 0.5;
            let rough_l = if g.on(x - PX, mid) { 0.0 } else { 1.0 };
            let rough_r = if g.on(x + w + PX, mid) { 0.0 } else { 1.0 };
            g.fronts.push(Front {
                x,
                top,
                w,
                rough_l,
                rough_r,
            });
        }
        let e = 0.008;
        let mut seen: Vec<(i64, i64, i8, i8)> = Vec::new();
        for p in g.pieces.clone() {
            for (cx, cy) in [
                (p.x, p.y),
                (p.x + p.w, p.y),
                (p.x, p.y + p.h),
                (p.x + p.w, p.y + p.h),
            ] {
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        if g.on(cx + sx * e, cy + sy * e)
                            || !g.on(cx - sx * e, cy + sy * e)
                            || !g.on(cx + sx * e, cy - sy * e)
                        {
                            continue;
                        }
                        let key = (
                            (cx * 1000.0).round() as i64,
                            (cy * 1000.0).round() as i64,
                            sx as i8,
                            sy as i8,
                        );
                        if !seen.contains(&key) {
                            seen.push(key);
                            g.concave.push((cx, cy, sx, sy));
                        }
                    }
                }
            }
            for (cx, sx) in [(p.x, -1.0), (p.x + p.w, 1.0)] {
                if !g.on(cx + sx * e, p.y + RAD * 0.5)
                    && !g.on(cx - sx * RAD * 0.5, p.y - e)
                    && !g.on(cx + sx * e, p.y - e)
                {
                    g.top_convex.push((cx, p.y, sx));
                }
                let by = p.y + p.h;
                if !g.on(cx + sx * e, by - RAD * 0.5)
                    && !g.on(cx - sx * RAD * 0.5, by + e)
                    && !g.on(cx + sx * e, by + e)
                {
                    g.front_convex.push((cx, by, sx));
                }
            }
        }
        let mut d = Draw::new(seed ^ 0x7475_6674);
        let (lo, hi) = (PAD, PAD + n as f64);
        let mut tries = 0;
        while g.tufts.len() < (n * n * 6) / 5 && tries < 20000 {
            tries += 1;
            let (px, py) = (d.u(lo, hi), d.u(lo, hi));
            let m = 0.07;
            if ![(-m, 0.0), (m, 0.0), (0.0, -0.12), (0.0, 0.03)]
                .iter()
                .all(|(dx, dy)| g.on(px + dx, py + dy))
            {
                continue;
            }
            if g.tufts
                .iter()
                .any(|(a, b)| (px - a).powi(2) + (py - b).powi(2) < 0.09)
            {
                continue;
            }
            g.tufts.push((px, py));
        }
        g
    }

    fn same(&self, r: usize, c: usize, rr: isize, cc: isize) -> bool {
        let n = self.n as isize;
        (0..n).contains(&rr)
            && (0..n).contains(&cc)
            && self.islands[rr as usize * self.n + cc as usize] == self.islands[r * self.n + c]
    }

    pub fn rect(&self, i: usize) -> (f64, f64, f64, f64) {
        let (r, c) = (i / self.n, i % self.n);
        (
            PAD + c as f64 + GX / 2.0,
            PAD + r as f64 + GY / 2.0,
            1.0 - GX,
            1.0 - GY,
        )
    }

    fn cell_pieces(&self, r: usize, c: usize) -> Vec<Rect> {
        let (x, y, w, h) = self.rect(r * self.n + c);
        let mut out = vec![Rect { x, y, w, h }];
        let east = self.same(r, c, r as isize, c as isize + 1);
        let south = self.same(r, c, r as isize + 1, c as isize);
        if east {
            out.push(Rect {
                x: x + w - EPS,
                y,
                w: GX + PX,
                h,
            });
        }
        if south {
            out.push(Rect {
                x,
                y: y + h - EPS,
                w,
                h: GY + PX,
            });
        }
        if east && south && self.same(r, c, r as isize + 1, c as isize + 1) {
            out.push(Rect {
                x: x + w - EPS,
                y: y + h - EPS,
                w: GX + PX,
                h: GY + PX,
            });
        }
        out
    }

    fn on(&self, px: f64, py: f64) -> bool {
        self.pieces
            .iter()
            .any(|q| q.x <= px && px <= q.x + q.w && q.y <= py && py <= q.y + q.h)
    }

    fn same_cells(&self, a: usize, b: usize) -> bool {
        self.islands[a] == self.islands[b]
    }
}

fn rrect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

#[allow(clippy::too_many_arguments)]
fn clear_corner(cr: &Context, cx: f64, cy: f64, sx: f64, sy: f64, r: f64, eu: f64, ev: f64) {
    let _ = cr.save();
    cr.translate(cx, cy);
    cr.scale(sx, sy);
    cr.move_to(eu, -r);
    cr.line_to(0.0, -r);
    cr.arc(-r, -r, r, 0.0, FRAC_PI_2);
    cr.line_to(-r, ev);
    cr.line_to(eu, ev);
    cr.close_path();
    cr.set_operator(Operator::Clear);
    fill(cr);
    let _ = cr.restore();
}

fn grass_gradient(g: &Geo, pal: &Palette) -> LinearGradient {
    let n = g.n as f64;
    let grad = LinearGradient::new(PAD, PAD, PAD + n * 0.35, PAD + n);
    let (r, gg, b) = rgb(pal.g0);
    grad.add_color_stop_rgb(0.0, r, gg, b);
    let (r, gg, b) = rgb(pal.g1);
    grad.add_color_stop_rgb(1.0, r, gg, b);
    grad
}

fn draw_water(cr: &Context, g: &Geo) {
    let n = g.n as f64;
    let fm = FRAME;
    rrect(
        cr,
        PAD - fm,
        PAD - fm,
        n + 2.0 * fm,
        n + SIDE + 2.0 * fm,
        0.23,
    );
    let w = LinearGradient::new(0.0, PAD, 0.0, PAD + n);
    let (r, gg, b) = rgb(0x5ea6f0);
    w.add_color_stop_rgb(0.0, r, gg, b);
    let (r, gg, b) = rgb(0x3584e4);
    w.add_color_stop_rgb(1.0, r, gg, b);
    let _ = cr.set_source(&w);
    fill(cr);
}

fn draw_dirt(cr: &Context, g: &Geo) {
    cr.push_group();
    for (k, f) in g.fronts.iter().enumerate() {
        let mut d = Draw::new(g.seed ^ (k as u64 * 7 + 1));
        let (x, top, w) = (f.x, f.top, f.w);
        let bot = top + SIDE;
        let (rl, rr) = (f.rough_l, f.rough_r);
        let shade = 0.1;
        let lift_h = 0.07;
        let lift = |px: f64| {
            let mut l: f64 = 0.0;
            for (dist, r_) in [(px - x, rl), (x + w - px, rr)] {
                if r_ > 0.0 && dist < shade {
                    let t = 1.0 - dist.max(0.0) / shade;
                    l = l.max(lift_h * (1.0 - (1.0 - t * t).max(0.0).sqrt()));
                }
            }
            l
        };
        cr.move_to(x, top - PX);
        cr.line_to(x + w, top - PX);
        let steps = 4;
        for i in 1..=steps {
            let t = f64::from(i) / f64::from(steps);
            let yy = top + (SIDE - lift_h * rr) * t;
            let inset = d.u(0.0, 0.025) * (0.4 + t) * rr;
            cr.line_to(x + w - inset, yy);
        }
        let mut xx = x + w - 0.01;
        while xx > x + 0.01 {
            cr.line_to(xx, bot - lift(xx) - d.u(0.0, 0.03));
            xx -= d.u(0.02, 0.04);
        }
        let mut pts = Vec::new();
        for i in (1..=steps).rev() {
            let t = f64::from(i - 1) / f64::from(steps);
            let yy = top + (SIDE - lift_h * rl) * t;
            let inset = d.u(0.0, 0.025) * (0.4 + t) * rl;
            pts.push((x + inset, yy));
        }
        cr.line_to(x + d.u(0.005, 0.03) * rl, bot - lift_h * rl);
        for (px, py) in pts {
            cr.line_to(px, py);
        }
        cr.close_path();
        let grad = LinearGradient::new(0.0, top, 0.0, bot);
        let (r, gg, b) = rgb(0x9b6a3f);
        grad.add_color_stop_rgb(0.0, r, gg, b);
        let (r, gg, b) = rgb(0x5e3d22);
        grad.add_color_stop_rgb(1.0, r, gg, b);
        let _ = cr.set_source(&grad);
        let _ = cr.fill_preserve();
        let sg = LinearGradient::new(x, 0.0, x + w, 0.0);
        sg.add_color_stop_rgba(0.0, 0.1, 0.05, 0.0, 0.35 * rl);
        sg.add_color_stop_rgba((shade / w).min(0.5), 0.1, 0.05, 0.0, 0.0);
        sg.add_color_stop_rgba((1.0 - shade / w).max(0.5), 0.1, 0.05, 0.0, 0.0);
        sg.add_color_stop_rgba(1.0, 0.1, 0.05, 0.0, 0.35 * rr);
        let _ = cr.set_source(&sg);
        fill(cr);
        for _ in 0..((w * 2.0) as usize).max(1) {
            let _ = cr.save();
            cr.translate(x + d.u(0.1, 0.9) * w, top + d.u(0.35, 0.7) * SIDE);
            cr.scale(d.u(0.08, 0.16), d.u(0.04, 0.07) * SIDE + PX);
            cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
            let _ = cr.restore();
            set(cr, if d.f() < 0.5 { 0x4a2f18 } else { 0xb07d4c }, 0.25);
            fill(cr);
        }
        for _ in 0..((w * 5.0) as usize).max(1) {
            cr.arc(
                x + d.u(0.04, 0.96) * w,
                top + d.u(0.35, 0.85) * SIDE,
                d.u(0.03, 0.07),
                0.0,
                TAU,
            );
            set(cr, if d.f() < 0.5 { 0x3d2814 } else { 0xc4945f }, 0.7);
            fill(cr);
        }
    }
    for f in &g.fronts {
        let yb = f.top + SIDE;
        for (cx, sx) in [(f.x, -1.0), (f.x + f.w, 1.0)] {
            if !g.on(cx + sx * PX, f.top + SIDE * 0.5) {
                clear_corner(cr, cx, yb, sx, 1.0, RAD, 0.011, 0.011);
            }
        }
    }
    let _ = cr.pop_group_to_source();
    let _ = cr.paint();
}

fn draw_grass(cr: &Context, g: &Geo, pal: &Palette) {
    let n = g.n;
    let grad = grass_gradient(g, pal);
    for p in &g.pieces {
        cr.rectangle(p.x, p.y, p.w, p.h);
    }
    let _ = cr.set_source(&grad);
    fill(cr);
    cr.set_line_width(0.033);
    cr.set_line_cap(LineCap::Round);
    cr.set_dash(&[0.0, 0.083], 0.0);
    set(cr, pal.seam.0, pal.seam.1);
    for i in 0..n * n {
        let (r, c) = (i / n, i % n);
        let (x, y, w, h) = g.rect(i);
        if g.same(r, c, r as isize, c as isize + 1) {
            let xx = x + w + GX / 2.0;
            cr.move_to(xx, y);
            cr.line_to(xx, y + h);
        }
        if g.same(r, c, r as isize + 1, c as isize) {
            let yy = y + h + GY / 2.0;
            cr.move_to(x, yy);
            cr.line_to(x + w, yy);
        }
    }
    stroke(cr);
    cr.set_dash(&[], 0.0);
    for (k, &(x, y, w)) in g.tops.iter().enumerate() {
        let mut d = Draw::new(g.seed ^ (k as u64 * 5 + 2));
        cr.move_to(x, y + EPS);
        let mut xx = x;
        while xx < x + w {
            let step = d.u(0.03, 0.06);
            let nx = (xx + step).min(x + w);
            let hgt = d.u(0.015, 0.05);
            cr.line_to((xx + nx) / 2.0 + d.u(-0.3, 0.3) * step, y - hgt);
            cr.line_to(nx, y + EPS);
            xx = nx;
        }
        cr.close_path();
    }
    let _ = cr.set_source(&grad);
    fill(cr);
    for (k, &(ex, ey, eh, dir)) in g.sides.iter().enumerate() {
        let mut d = Draw::new(g.seed ^ (k as u64 * 13 + 3));
        cr.move_to(ex - dir * EPS, ey);
        let mut yy = ey;
        while yy < ey + eh {
            let step = d.u(0.03, 0.06);
            let ny = (yy + step).min(ey + eh);
            let jut = d.u(0.012, 0.035);
            cr.line_to(ex + dir * jut, yy - d.u(0.15, 0.45) * step);
            cr.line_to(ex - dir * EPS, ny);
            yy = ny;
        }
        cr.close_path();
    }
    let _ = cr.set_source(&grad);
    fill(cr);
    for (k, f) in g.fronts.iter().enumerate() {
        let mut d = Draw::new(g.seed ^ (k as u64 * 11 + 4));
        let (x, top, w) = (f.x, f.top, f.w);
        cr.move_to(x, top - EPS);
        cr.line_to(x, top + BAND);
        let mut xx = x;
        while xx < x + w {
            let step = d.u(0.03, 0.06);
            let nx = (xx + step).min(x + w);
            let hgt = d.u(0.012, 0.035);
            cr.line_to((xx + nx) / 2.0 + d.u(-0.3, 0.3) * step, top + BAND + hgt);
            cr.line_to(nx, top + BAND);
            xx = nx;
        }
        cr.line_to(x + w, top - EPS);
        cr.close_path();
    }
    set(cr, pal.band, 1.0);
    fill(cr);
    for (k, f) in g.fronts.iter().enumerate() {
        let mut d = Draw::new(g.seed ^ (k as u64 * 3 + 5));
        let (x, top, w) = (f.x, f.top, f.w);
        cr.move_to(x, top - 0.017);
        cr.line_to(x, top);
        let mut xx = x;
        while xx < x + w {
            let step = d.u(0.03, 0.06);
            let nx = (xx + step).min(x + w);
            let hgt = d.u(0.012, 0.04);
            cr.line_to((xx + nx) / 2.0 + d.u(-0.3, 0.3) * step, top + hgt);
            cr.line_to(nx, top);
            xx = nx;
        }
        cr.line_to(x + w, top - 0.017);
        cr.close_path();
    }
    let _ = cr.set_source(&grad);
    fill(cr);
    for &(cx, cy, sx, sy) in &g.concave {
        let layers: &[(f64, bool)] = if sy > 0.0 {
            &[(BAND, true), (0.0, false)]
        } else {
            &[(0.0, false)]
        };
        for &(off, band) in layers {
            let _ = cr.save();
            cr.translate(cx, cy + off);
            cr.scale(sx, sy);
            cr.move_to(0.0, -off);
            cr.line_to(0.0, 0.0);
            cr.line_to(RAD, 0.0);
            cr.arc_negative(RAD, RAD, RAD, -FRAC_PI_2, PI);
            cr.close_path();
            let _ = cr.restore();
            if band {
                set(cr, pal.band, 1.0);
            } else {
                let _ = cr.set_source(&grad);
            }
            fill(cr);
        }
    }
    cr.set_line_cap(LineCap::Round);
    cr.set_line_width(0.022);
    set(cr, pal.tuft, 0.75);
    for &(px, py) in &g.tufts {
        for (dx, hh) in [(-0.035, 0.07), (0.0, 0.1), (0.035, 0.075)] {
            cr.move_to(px + dx * 0.4, py);
            cr.curve_to(
                px + dx * 0.5,
                py - hh * 0.5,
                px + dx,
                py - hh * 0.8,
                px + dx * 1.3,
                py - hh,
            );
        }
    }
    stroke(cr);
    for &(cx, cy, sx) in &g.top_convex {
        clear_corner(cr, cx, cy, sx, -1.0, RAD, 0.045, 0.06);
    }
    for &(cx, by, sx) in &g.front_convex {
        let _ = cr.save();
        cr.translate(cx, by);
        cr.scale(sx, 1.0);
        cr.move_to(0.0, -RAD);
        cr.arc(-RAD, -RAD, RAD, 0.0, FRAC_PI_2);
        cr.line_to(-RAD, 0.045);
        cr.line_to(0.0, 0.045);
        cr.close_path();
        let _ = cr.restore();
        set(cr, pal.band, 1.0);
        fill(cr);
        clear_corner(cr, cx, by + BAND, sx, 1.0, RAD, 0.045, 0.045);
        let _ = cr.save();
        cr.translate(cx, by);
        cr.scale(sx, 1.0);
        cr.rectangle(0.0, -RAD * 1.5, 0.045, RAD * 1.5 + BAND - RAD + PX);
        cr.set_operator(Operator::Clear);
        fill(cr);
        let _ = cr.restore();
    }
}

fn overlay(cr: &Context, g: &Geo, cells: &[usize], pal: &Palette) {
    let n = g.n;
    let _ = cr.save();
    for &i in cells {
        let (r, c) = (i / n, i % n);
        let (x, y, w, h) = g.rect(i);
        let ext = |dr: isize, dc: isize, out: f64| {
            let gap = if dc != 0 { GX } else { GY } / 2.0;
            if !g.same(r, c, r as isize + dr, c as isize + dc) {
                return out;
            }
            let j = ((r as isize + dr) as usize) * n + (c as isize + dc) as usize;
            if cells.contains(&j) { gap + PX } else { gap }
        };
        let (l, rr) = (ext(0, -1, 0.06), ext(0, 1, 0.06));
        let (t, b) = (ext(-1, 0, 0.07), ext(1, 0, 0.17));
        cr.rectangle(x - l, y - t, w + l + rr, h + t + b);
    }
    cr.clip();
    cr.push_group();
    draw_grass(cr, g, pal);
    let _ = cr.pop_group_to_source();
    let _ = cr.paint();
    let _ = cr.restore();
    let grad = grass_gradient(g, pal);
    for &i in cells {
        let (r, c) = (i / n, i % n);
        let (x, y, w, h) = g.rect(i);
        for (dr, dc) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
            if !g.same(r, c, r as isize + dr, c as isize + dc) {
                continue;
            }
            let j = ((r as isize + dr) as usize) * n + (c as isize + dc) as usize;
            if cells.contains(&j) {
                continue;
            }
            let mut d =
                Draw::new(g.seed ^ (i as u64 * 131 + (dr + 1) as u64 * 5 + (dc + 1) as u64));
            let joined = |cc: usize, rr2: usize| g.same_cells(i, rr2 * n + cc);
            if dr != 0 {
                let dr = dr as f64;
                let ey = if dr < 0.0 {
                    y - GY / 2.0
                } else {
                    y + h + GY / 2.0
                };
                let xa = x - if c > 0 && joined(c - 1, r) {
                    GX / 2.0
                } else {
                    0.0
                };
                let xb = x
                    + w
                    + if c + 1 < n && joined(c + 1, r) {
                        GX / 2.0
                    } else {
                        0.0
                    };
                cr.move_to(xa, ey - dr * 0.008);
                let mut xx = xa;
                while xx < xb {
                    let step = d.u(0.03, 0.06);
                    let nx = (xx + step).min(xb);
                    let hgt = d.u(0.015, 0.045);
                    cr.line_to((xx + nx) / 2.0 + d.u(-0.3, 0.3) * step, ey + dr * hgt);
                    cr.line_to(nx, ey);
                    xx = nx;
                }
                cr.line_to(xb, ey - dr * 0.008);
            } else {
                let dc = dc as f64;
                let ex = if dc < 0.0 {
                    x - GX / 2.0
                } else {
                    x + w + GX / 2.0
                };
                let ya = y - if r > 0 && joined(c, r - 1) {
                    GY / 2.0
                } else {
                    0.0
                };
                let yb = y
                    + h
                    + if r + 1 < n && joined(c, r + 1) {
                        GY / 2.0
                    } else {
                        0.0
                    };
                cr.move_to(ex - dc * 0.008, ya);
                let mut yy = ya;
                while yy < yb {
                    let step = d.u(0.03, 0.06);
                    let ny = (yy + step).min(yb);
                    let jut = d.u(0.012, 0.035);
                    cr.line_to(ex + dc * jut, yy - d.u(0.15, 0.45) * step);
                    cr.line_to(ex, ny);
                    yy = ny;
                }
                cr.line_to(ex - dc * 0.008, yb);
            }
            cr.close_path();
            let _ = cr.set_source(&grad);
            fill(cr);
        }
    }
}

pub struct Scene<'a> {
    pub marks: &'a [Mark],
    pub dry: &'a [usize],
    pub selected: Option<usize>,
    pub pulse: f64,
}

pub fn draw_land(cr: &Context, g: &Geo) {
    draw_water(cr, g);
    draw_dirt(cr, g);
    cr.push_group();
    draw_grass(cr, g, &GREEN);
    let _ = cr.pop_group_to_source();
    let _ = cr.paint();
}

pub fn draw_play(cr: &Context, g: &Geo, s: &Scene) {
    let dry: Vec<usize> = s
        .dry
        .iter()
        .copied()
        .filter(|&i| Some(i) != s.selected)
        .collect();
    if !dry.is_empty() {
        overlay(cr, g, &dry, &SANDY);
    }
    if let Some(i) = s.selected {
        let pal = if s.dry.contains(&i) { DRY_LUSH } else { LUSH };
        overlay(cr, g, &[i], &pal);
    }
    for (i, m) in s.marks.iter().enumerate() {
        if *m != Mark::Twigs {
            continue;
        }
        let (x, y, w, h) = g.rect(i);
        let mut d = Draw::new(g.seed ^ (i as u64 * 31 + 9));
        let _ = cr.save();
        cr.translate(x + w / 2.0, y + h / 2.0);
        cr.rotate(f64::from(d.rng.below(4) as u32) * FRAC_PI_2);
        if d.f() < 0.5 {
            cr.scale(-1.0, 1.0);
        }
        twigs(cr, d.rng.below(2) as u8);
        let _ = cr.restore();
    }
    for (i, m) in s.marks.iter().enumerate() {
        if *m != Mark::Tortoise {
            continue;
        }
        let (x, y, w, h) = g.rect(i);
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let mut d = Draw::new(g.seed ^ (i as u64 * 7 + 100));
        let _ = cr.save();
        cr.translate(cx, cy + 0.18);
        cr.scale(s.pulse, s.pulse);
        if d.f() < 0.5 {
            cr.scale(-1.0, 1.0);
        }
        tortoise(cr, 0.0, -0.18);
        let _ = cr.restore();
    }
}

/// Two crossed twigs, about half a block across, centred on the origin.
pub fn twigs(cr: &Context, variant: u8) {
    let mut d = Draw::new(u64::from(variant) * 977 + 13);
    let a0 = PI / 4.0 + d.u(-0.12, 0.12);
    d.u(0.0, 1.0);
    d.u(0.0, 1.0);
    let a1 = -PI / 4.0 + d.u(-0.12, 0.12);
    type Spec = (f64, f64, f64, f64, f64, f64, Option<(f64, f64, f64)>);
    let specs: [Spec; 2] = if variant == 0 {
        [
            (a0, 0.2, 0.19, 0.006, 0.024, 0.014, Some((0.7, -0.6, 0.07))),
            (a1, 0.18, 0.2, -0.005, 0.022, 0.013, None),
        ]
    } else {
        [
            (a0, 0.19, 0.2, -0.01, 0.022, 0.015, None),
            (a1, 0.2, 0.17, 0.004, 0.025, 0.014, Some((0.3, 0.55, 0.06))),
        ]
    };
    const N: usize = 20;
    let centre = |sp: &Spec| -> Vec<(f64, f64, f64)> {
        let (ang, la, lb, bend, w0, w1, _) = *sp;
        let (ca, sa) = (ang.cos(), ang.sin());
        (0..=N)
            .map(|i| {
                let t = -1.0 + 2.0 * i as f64 / N as f64;
                let d = t * if t < 0.0 { la } else { lb };
                let off = bend * (1.0 - t * t);
                (
                    ca * d - sa * off,
                    sa * d + ca * off,
                    w0 + (w1 - w0) * (t + 1.0) / 2.0,
                )
            })
            .collect()
    };
    let body = |sp: &Spec, cl: &[(f64, f64, f64)]| {
        let mut left = Vec::new();
        let mut right = Vec::new();
        for i in 0..=N {
            let (j, k) = ((i + 1).min(N), i.saturating_sub(1));
            let (tx, ty) = (cl[j].0 - cl[k].0, cl[j].1 - cl[k].1);
            let tl = tx.hypot(ty).max(1e-9);
            let (nx, ny) = (-ty / tl, tx / tl);
            let (x, y, w) = cl[i];
            left.push((x + nx * w, y + ny * w));
            right.push((x - nx * w, y - ny * w));
        }
        right.reverse();
        let mut pts = left.into_iter().chain(right);
        let (x0, y0) = pts.next().unwrap();
        cr.move_to(x0, y0);
        for (x, y) in pts {
            cr.line_to(x, y);
        }
        cr.close_path();
        if let Some((at, turn, len)) = sp.6 {
            let (x, y, _) = cl[(N as f64 * at) as usize];
            let a2 = sp.0 + turn;
            cr.move_to(x, y);
            cr.line_to(x + a2.cos() * len, y + a2.sin() * len);
        }
    };
    cr.set_line_cap(LineCap::Round);
    for sp in &specs {
        let cl = centre(sp);
        let _ = cr.save();
        cr.translate(0.012, 0.02);
        body(sp, &cl);
        cr.set_source_rgba(0.0, 0.1, 0.0, 0.22);
        let _ = cr.fill_preserve();
        cr.set_line_width(0.022);
        stroke(cr);
        let _ = cr.restore();
    }
    for sp in &specs {
        let cl = centre(sp);
        body(sp, &cl);
        let grad = LinearGradient::new(-0.2, -0.2, 0.2, 0.2);
        let (r, g, b) = rgb(0x9a7048);
        grad.add_color_stop_rgb(0.0, r, g, b);
        let (r, g, b) = rgb(0x6e4c2e);
        grad.add_color_stop_rgb(1.0, r, g, b);
        let _ = cr.set_source(&grad);
        let _ = cr.fill_preserve();
        cr.set_line_width(0.022);
        let _ = cr.stroke_preserve();
        cr.set_line_width(0.006);
        cr.set_line_join(LineJoin::Round);
        set(cr, 0x3f2a18, 0.8);
        stroke(cr);
        let (x, y, w) = cl[0];
        cr.arc(x, y, w * 0.85, 0.0, TAU);
        set(cr, 0xd1ac74, 1.0);
        fill(cr);
        cr.move_to(cl[3].0, cl[3].1);
        for &(x, y, w) in &cl[4..N - 3] {
            cr.line_to(x - w * 0.35, y - w * 0.35);
        }
        cr.set_line_width(0.006);
        cr.set_source_rgba(1.0, 0.92, 0.8, 0.35);
        stroke(cr);
    }
}

fn catmull(pts: &[(f64, f64)], f: f64) -> f64 {
    let last = pts.len() - 2;
    for i in 0..=last {
        let ((f1, h1), (f2, h2)) = (pts[i], pts[i + 1]);
        if f <= f2 || i == last {
            let h0 = if i > 0 { pts[i - 1].1 } else { 2.0 * h1 - h2 };
            let h3 = if i + 2 < pts.len() {
                pts[i + 2].1
            } else {
                2.0 * h2 - h1
            };
            let t = ((f - f1) / (f2 - f1)).clamp(0.0, 1.0);
            return 0.5
                * (2.0 * h1
                    + (-h0 + h2) * t
                    + (2.0 * h0 - 5.0 * h1 + 4.0 * h2 - h3) * t * t
                    + (-h0 + 3.0 * h1 - 3.0 * h2 + h3) * t * t * t);
        }
    }
    0.0
}

fn vgrad(y0: f64, y1: f64, top: u32, bottom: u32) -> LinearGradient {
    let g = LinearGradient::new(0.0, y0, 0.0, y1);
    let (r, gg, b) = rgb(top);
    g.add_color_stop_rgb(0.0, r, gg, b);
    let (r, gg, b) = rgb(bottom);
    g.add_color_stop_rgb(1.0, r, gg, b);
    g
}

/// A saddleback tortoise facing right, standing with its feet around (cx, cy + 0.18).
pub fn tortoise(cr: &Context, cx: f64, cy: f64) {
    let u = 0.9;
    let base = cy + u * 0.2;
    let (l, r) = (cx - u * 0.33, cx + u * 0.22);
    let skin = |y0: f64, y1: f64| vgrad(y0, y1, 0xa39d8c, 0x77715f);
    let far = SolidPattern::from_rgb(
        0x5e as f64 / 255.0,
        0x59 as f64 / 255.0,
        0x4b as f64 / 255.0,
    );
    const TOP: [(f64, f64); 6] = [
        (0.0, 0.22),
        (0.2, 0.36),
        (0.45, 0.425),
        (0.68, 0.415),
        (0.87, 0.435),
        (1.0, 0.47),
    ];
    const BOT: [(f64, f64); 5] = [
        (0.0, 0.14),
        (0.25, 0.1),
        (0.6, 0.105),
        (0.82, 0.15),
        (1.0, 0.24),
    ];
    let x_at = |f: f64| l + (r - l) * f;
    let top_y = |f: f64| base - u * catmull(&TOP, f);
    let bot_y = |f: f64| base - u * catmull(&BOT, f);
    let shell = || {
        const N: usize = 40;
        cr.move_to(x_at(0.0), top_y(0.0));
        for i in 1..=N {
            let f = i as f64 / N as f64;
            cr.line_to(x_at(f), top_y(f));
        }
        cr.curve_to(
            r + u * 0.02,
            top_y(1.0) + u * 0.06,
            r + u * 0.01,
            bot_y(1.0) - u * 0.04,
            x_at(1.0),
            bot_y(1.0),
        );
        for i in (0..=N).rev() {
            let f = i as f64 / N as f64;
            cr.line_to(x_at(f), bot_y(f));
        }
        cr.curve_to(
            l - u * 0.06,
            bot_y(0.0) + u * 0.01,
            l - u * 0.05,
            top_y(0.0) + u * 0.03,
            x_at(0.0),
            top_y(0.0),
        );
        cr.close_path();
    };
    let foot = |fcx: f64, fcy: f64, src: &gtk::cairo::Pattern, toes: bool| {
        let _ = cr.save();
        cr.translate(fcx, fcy);
        cr.scale(u * 0.065, u * 0.035);
        cr.arc(0.0, 0.0, 1.0, PI, TAU);
        cr.line_to(1.0, 0.75);
        cr.line_to(-1.0, 0.75);
        cr.close_path();
        let _ = cr.restore();
        let _ = cr.set_source(src);
        fill(cr);
        if toes {
            let bot = fcy + u * 0.035 * 0.75;
            for t in [-0.04, 0.0, 0.04] {
                cr.new_sub_path();
                cr.arc(fcx + u * t, bot, u * 0.017, PI, TAU);
            }
            cr.set_line_cap(LineCap::Butt);
            cr.set_line_width(u * 0.007);
            set(cr, 0x3d3a30, 0.5);
            stroke(cr);
        }
    };
    let hind = |hx: f64, src: &gtk::cairo::Pattern, lift: f64| {
        cr.set_line_cap(LineCap::Round);
        let hy = base - u * 0.17;
        let (kx, ky) = (hx - u * 0.04, base - u * 0.1 - lift * 0.5);
        let (fx, fy) = (hx - u * 0.085, base - u * 0.07 - lift);
        cr.move_to(hx, hy);
        cr.curve_to(
            hx - u * 0.01,
            hy + u * 0.03,
            kx + u * 0.01,
            ky - u * 0.02,
            kx,
            ky,
        );
        cr.curve_to(kx - u * 0.015, ky + u * 0.015, fx + u * 0.02, fy, fx, fy);
        cr.set_line_width(u * 0.1);
        let _ = cr.set_source(src);
        stroke(cr);
        foot(fx - u * 0.005, base - u * 0.025 - lift, src, lift == 0.0);
    };
    let front = |dx: f64, src: &gtk::cairo::Pattern, lift: f64| {
        let (sx, sy) = (r - u * 0.07 + dx, base - u * 0.27);
        let (kx, ky) = (r + u * 0.03 + dx, base - u * 0.13 - lift * 0.5);
        let (fx, fy) = (r - u * 0.005 + dx, base - u * 0.03 - lift);
        cr.set_line_join(LineJoin::Round);
        cr.move_to(sx, sy);
        cr.curve_to(
            sx + u * 0.05,
            sy + u * 0.03,
            kx - u * 0.01,
            ky - u * 0.05,
            kx,
            ky,
        );
        cr.curve_to(
            kx + u * 0.005,
            ky + u * 0.04,
            fx + u * 0.01,
            fy - u * 0.04,
            fx,
            fy,
        );
        cr.set_line_width(u * 0.1);
        cr.set_line_cap(LineCap::Butt);
        let _ = cr.set_source(src);
        stroke(cr);
        foot(fx + u * 0.01, base - u * 0.025 - lift, src, lift == 0.0);
    };
    let _ = cr.save();
    cr.translate(cx - u * 0.02, base - u * 0.022);
    cr.scale(u * 0.37, u * 0.062);
    cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
    let _ = cr.restore();
    cr.set_source_rgba(0.0, 0.1, 0.0, 0.22);
    fill(cr);
    hind(cx - u * 0.09, &far, u * 0.05);
    front(-u * 0.07, &far, u * 0.05);
    let (nx0, ny0) = (r - u * 0.06, base - u * 0.3);
    let (hx, hy) = (r + u * 0.13, base - u * 0.6);
    cr.set_line_cap(LineCap::Round);
    cr.move_to(nx0, ny0);
    cr.curve_to(
        nx0 + u * 0.12,
        ny0 - u * 0.02,
        hx - u * 0.04,
        hy + u * 0.18,
        hx - u * 0.03,
        hy + u * 0.03,
    );
    cr.set_line_width(u * 0.095);
    let _ = cr.set_source(skin(hy, ny0));
    stroke(cr);
    let _ = cr.save();
    cr.translate(hx, hy);
    cr.rotate(-0.25);
    cr.scale(u * 0.095, u * 0.072);
    cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
    let _ = cr.restore();
    let _ = cr.set_source(skin(hy - u * 0.08, hy + u * 0.08));
    fill(cr);
    let (ex, ey) = (hx + u * 0.015, hy - u * 0.02);
    cr.arc(ex, ey, u * 0.024, 0.0, TAU);
    set(cr, 0x241f31, 1.0);
    fill(cr);
    cr.arc(ex + u * 0.008, ey - u * 0.009, u * 0.008, 0.0, TAU);
    cr.set_source_rgb(1.0, 1.0, 1.0);
    fill(cr);
    let _ = cr.save();
    cr.translate(hx - u * 0.005, hy + u * 0.025);
    cr.scale(u * 0.022, u * 0.013);
    cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
    let _ = cr.restore();
    set(cr, 0xf66151, 0.35);
    fill(cr);
    cr.arc(hx + u * 0.055, hy - u * 0.002, u * 0.025, 0.2, 1.5);
    cr.set_line_width(u * 0.011);
    set(cr, 0x3d3846, 1.0);
    stroke(cr);
    front(0.0, &skin(base - u * 0.27, base), 0.0);
    cr.move_to(l + u * 0.06, base - u * 0.16);
    cr.curve_to(
        l,
        base - u * 0.16,
        l - u * 0.05,
        base - u * 0.12,
        l - u * 0.065,
        base - u * 0.075,
    );
    cr.curve_to(
        l - u * 0.055,
        base - u * 0.065,
        l - u * 0.035,
        base - u * 0.075,
        l - u * 0.01,
        base - u * 0.09,
    );
    cr.curve_to(
        l + u * 0.02,
        base - u * 0.1,
        l + u * 0.05,
        base - u * 0.1,
        l + u * 0.08,
        base - u * 0.1,
    );
    cr.close_path();
    let _ = cr.set_source(skin(base - u * 0.16, base - u * 0.07));
    fill(cr);
    hind(cx - u * 0.17, &skin(base - u * 0.17, base), 0.0);
    shell();
    let _ = cr.set_source(vgrad(base - u * 0.44, base - u * 0.09, 0x6d6c55, 0x3b3a2d));
    fill(cr);
    let _ = cr.save();
    shell();
    cr.clip();
    let at = |fx: f64, fy: f64| {
        let fx = fx.clamp(0.0, 1.0);
        (x_at(fx), top_y(fx) + (bot_y(fx) - top_y(fx)) * fy)
    };
    let rows: [((f64, f64), &[f64]); 3] = [
        ((-0.2, 0.42), &[0.05, 0.36, 0.66, 0.97]),
        ((0.42, 0.8), &[-0.1, 0.2, 0.47, 0.74, 1.05]),
        (
            (0.8, 1.2),
            &[
                -1.0 / 7.0,
                0.0,
                1.0 / 7.0,
                2.0 / 7.0,
                3.0 / 7.0,
                4.0 / 7.0,
                5.0 / 7.0,
                6.0 / 7.0,
                1.0,
                8.0 / 7.0,
            ],
        ),
    ];
    for ((y0, y1), xs) in rows {
        for w in xs.windows(2) {
            let (x0, x1) = (w[0], w[1]);
            const M: usize = 6;
            let mut pts = Vec::new();
            for i in 0..=M {
                pts.push(at(x0 + (x1 - x0) * i as f64 / M as f64, y0));
            }
            for i in 1..=M {
                pts.push(at(x1, y0 + (y1 - y0) * i as f64 / M as f64));
            }
            for i in (0..M).rev() {
                pts.push(at(x0 + (x1 - x0) * i as f64 / M as f64, y1));
            }
            for i in (1..M).rev() {
                pts.push(at(x0, y0 + (y1 - y0) * i as f64 / M as f64));
            }
            let mx = pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64;
            let my = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
            cr.new_path();
            for (k, &(qx, qy)) in pts.iter().enumerate() {
                let (dx, dy) = (qx - mx, qy - my);
                let d = dx.hypot(dy).max(1e-9);
                let s = ((d - u * 0.018) / d).max(0.0);
                if k == 0 {
                    cr.move_to(mx + dx * s, my + dy * s);
                } else {
                    cr.line_to(mx + dx * s, my + dy * s);
                }
            }
            cr.close_path();
            cr.set_line_join(LineJoin::Round);
            cr.set_line_width(u * 0.02);
            set(cr, 0x7a795f, 1.0);
            let _ = cr.fill_preserve();
            let _ = cr.stroke_preserve();
            let gg = LinearGradient::new(0.0, base - u * 0.45, 0.0, base - u * 0.08);
            gg.add_color_stop_rgba(0.0, 1.0, 1.0, 0.9, 0.1);
            gg.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.25);
            let _ = cr.set_source(&gg);
            fill(cr);
        }
    }
    let _ = cr.save();
    cr.translate(cx - u * 0.1, base - u * 0.34);
    cr.rotate(-0.2);
    cr.scale(u * 0.11, u * 0.035);
    cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
    let _ = cr.restore();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.2);
    fill(cr);
    let _ = cr.restore();
    shell();
    cr.set_line_width(u * 0.014);
    cr.set_line_join(LineJoin::Round);
    set(cr, 0x25241b, 0.8);
    stroke(cr);
}
