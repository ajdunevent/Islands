use crate::paint::{self, Geo, Scene};
use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use islands::core::grid::Mark;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy)]
pub enum Action {
    Forward,
    Backward,
    Set(Mark),
}

#[derive(Default)]
struct State {
    geo: Option<Geo>,
    marks: Vec<Mark>,
    dry: Vec<usize>,
    hinted: Option<usize>,
    pulse: f64,
    land: Option<(i32, i32, cairo::ImageSurface)>,
}

type Handler = Rc<RefCell<Option<Box<dyn Fn(usize, Action)>>>>;

pub struct BoardView {
    pub widget: gtk::Overlay,
    canvas: gtk::DrawingArea,
    grid: gtk::Grid,
    tiles: RefCell<Vec<gtk::DrawingArea>>,
    state: Rc<RefCell<State>>,
    handler: Handler,
}

impl BoardView {
    pub fn new() -> Rc<Self> {
        let state = Rc::new(RefCell::new(State {
            pulse: 1.0,
            ..Default::default()
        }));
        let canvas = gtk::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .can_target(false)
            .build();
        let grid = gtk::Grid::builder()
            .row_homogeneous(true)
            .column_homogeneous(true)
            .build();
        let overlay = gtk::Overlay::builder().child(&canvas).build();
        overlay.add_overlay(&grid);
        overlay.add_css_class("board");
        overlay.set_accessible_role(gtk::AccessibleRole::Grid);
        overlay.update_property(&[gtk::accessible::Property::Label("Board")]);
        let st = state.clone();
        overlay.connect_get_child_position(move |o, child| {
            let s = st.borrow();
            let g = s.geo.as_ref()?;
            let (w, _) = paint::extent(g.n);
            let scale = f64::from(o.width()) / w;
            let x = (paint::PAD * scale).round() as i32;
            let side = (g.n as f64 * scale).round() as i32;
            let _ = child;
            Some(gdk::Rectangle::new(x, x, side, side))
        });
        let view = Rc::new(Self {
            widget: overlay,
            canvas,
            grid,
            tiles: RefCell::default(),
            state,
            handler: Rc::default(),
        });
        let weak = Rc::downgrade(&view);
        view.canvas.set_draw_func(move |_, cr, w, h| {
            if let Some(v) = weak.upgrade() {
                v.draw(cr, w, h);
            }
        });
        view
    }

    pub fn connect_action(&self, f: impl Fn(usize, Action) + 'static) {
        *self.handler.borrow_mut() = Some(Box::new(f));
    }

    pub fn ratio(&self) -> f64 {
        let n = self.state.borrow().geo.as_ref().map_or(6, |g| g.n);
        let (w, h) = paint::extent(n);
        w / h
    }

    pub fn set_puzzle(self: &Rc<Self>, n: usize, islands: &[u8], seed: u64) {
        {
            let mut s = self.state.borrow_mut();
            s.geo = Some(Geo::new(n, islands, seed));
            s.marks = vec![Mark::Empty; n * n];
            s.dry.clear();
            s.hinted = None;
            s.pulse = 1.0;
            s.land = None;
        }
        while let Some(c) = self.grid.first_child() {
            self.grid.remove(&c);
        }
        let mut tiles = Vec::with_capacity(n * n);
        for i in 0..n * n {
            let tile = gtk::DrawingArea::builder()
                .accessible_role(gtk::AccessibleRole::Button)
                .focusable(true)
                .hexpand(true)
                .vexpand(true)
                .build();
            self.attach_input(&tile, i);
            self.grid
                .attach(&tile, (i % n) as i32, (i / n) as i32, 1, 1);
            tiles.push(tile);
        }
        *self.tiles.borrow_mut() = tiles;
        self.update_labels();
        self.widget.queue_resize();
        self.redraw();
    }

    pub fn set_marks(&self, marks: &[Mark]) {
        self.state.borrow_mut().marks = marks.to_vec();
        self.update_labels();
        self.redraw();
    }

    pub fn set_dry(&self, cells: Vec<usize>) {
        self.state.borrow_mut().dry = cells;
        self.redraw();
    }

    pub fn set_hinted(&self, cell: Option<usize>) {
        self.state.borrow_mut().hinted = cell;
        if let Some(i) = cell {
            self.focus_cell(i);
        }
        self.redraw();
    }

    pub fn focus_cell(&self, i: usize) {
        if let Some(t) = self.tiles.borrow().get(i) {
            t.grab_focus();
        }
    }

    pub fn redraw(&self) {
        self.canvas.queue_draw();
    }

    pub fn pulse(&self, done: impl FnOnce() + 'static) {
        let start = Rc::new(Cell::new(None::<i64>));
        let state = self.state.clone();
        let canvas = self.canvas.clone();
        let done = RefCell::new(Some(done));
        self.canvas.add_tick_callback(move |_, clock| {
            let now = clock.frame_time();
            let t0 = start.get().unwrap_or_else(|| {
                start.set(Some(now));
                now
            });
            let t = (now - t0) as f64 / 700_000.0;
            let stop = t >= 1.0;
            state.borrow_mut().pulse = if stop {
                1.0
            } else {
                1.0 + 0.15 * (t * std::f64::consts::PI).sin()
            };
            canvas.queue_draw();
            if stop {
                if let Some(f) = done.borrow_mut().take() {
                    f();
                }
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    fn selected(&self) -> Option<usize> {
        let focused = self
            .tiles
            .borrow()
            .iter()
            .position(|t| t.has_visible_focus());
        focused.or(self.state.borrow().hinted)
    }

    fn draw(&self, cr: &cairo::Context, width: i32, height: i32) {
        let selected = self.selected();
        let mut s = self.state.borrow_mut();
        let Some(geo) = s.geo.as_ref() else { return };
        let (w, _) = paint::extent(geo.n);
        let scale = f64::from(width) / w;
        let stale = !matches!(&s.land, Some((lw, lh, _)) if *lw == width && *lh == height);
        if stale {
            let factor = self.canvas.scale_factor().max(1);
            if let Ok(surface) =
                cairo::ImageSurface::create(cairo::Format::ARgb32, width * factor, height * factor)
            {
                surface.set_device_scale(f64::from(factor), f64::from(factor));
                if let Ok(c) = cairo::Context::new(&surface) {
                    c.scale(scale, scale);
                    paint::draw_land(&c, geo);
                }
                s.land = Some((width, height, surface));
            }
        }
        if let Some((_, _, surface)) = &s.land {
            let _ = cr.set_source_surface(surface, 0.0, 0.0);
            let _ = cr.paint();
        }
        let s = &*s;
        let Some(geo) = s.geo.as_ref() else { return };
        cr.scale(scale, scale);
        paint::draw_play(
            cr,
            geo,
            &Scene {
                marks: &s.marks,
                dry: &s.dry,
                selected,
                pulse: s.pulse,
            },
        );
    }

    fn update_labels(&self) {
        let s = self.state.borrow();
        let Some(g) = s.geo.as_ref() else { return };
        for (i, tile) in self.tiles.borrow().iter().enumerate() {
            let what = match s.marks.get(i) {
                Some(Mark::Tortoise) => "tortoise",
                Some(Mark::Twigs) => "twigs",
                _ => "empty",
            };
            let label = format!("Row {}, column {}, {what}", i / g.n + 1, i % g.n + 1);
            tile.update_property(&[gtk::accessible::Property::Label(&label)]);
        }
    }

    fn attach_input(self: &Rc<Self>, tile: &gtk::DrawingArea, i: usize) {
        let long_pressed = Rc::new(Cell::new(false));
        let fire = {
            let handler = self.handler.clone();
            move |a: Action| {
                if let Some(f) = handler.borrow().as_ref() {
                    f(i, a);
                }
            }
        };
        let click = gtk::GestureClick::builder().button(0).build();
        let lp = long_pressed.clone();
        let f = fire.clone();
        click.connect_released(move |g, _, _, _| {
            g.set_state(gtk::EventSequenceState::Claimed);
            if let Some(w) = g.widget() {
                if let Some(win) = w.root().and_downcast::<gtk::Window>() {
                    win.set_focus_visible(false);
                }
                w.grab_focus();
            }
            if lp.replace(false) {
                return;
            }
            if g.current_button() == gdk::BUTTON_SECONDARY {
                f(Action::Backward);
            } else {
                f(Action::Forward);
            }
        });
        tile.add_controller(click);
        let long = gtk::GestureLongPress::new();
        let lp = long_pressed.clone();
        let f = fire.clone();
        long.connect_pressed(move |_, _, _| {
            lp.set(true);
            f(Action::Backward);
        });
        long.connect_cancelled(move |_| long_pressed.set(false));
        tile.add_controller(long);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            let action = match key {
                gdk::Key::space | gdk::Key::Return | gdk::Key::KP_Enter => Action::Forward,
                gdk::Key::BackSpace | gdk::Key::Delete => Action::Set(Mark::Empty),
                gdk::Key::t | gdk::Key::T => Action::Set(Mark::Tortoise),
                gdk::Key::x | gdk::Key::X => Action::Set(Mark::Twigs),
                _ => return glib::Propagation::Proceed,
            };
            fire(action);
            glib::Propagation::Stop
        });
        tile.add_controller(keys);
        let focus = gtk::EventControllerFocus::new();
        let canvas = self.canvas.clone();
        focus.connect_enter(move |_| canvas.queue_draw());
        let canvas = self.canvas.clone();
        focus.connect_leave(move |_| canvas.queue_draw());
        tile.add_controller(focus);
    }
}
