use crate::board::{Action, BoardView};
use crate::dialogs;
use crate::storage::{self, Progress, Record, Settings};
use adw::prelude::*;
use gtk::{gio, glib};
use islands::core::game::Game;
use islands::core::generator::Seed;
use islands::core::grid::{Mark, SIZES};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const SETTLE: Duration = Duration::from_millis(1000);

#[derive(Default)]
struct Timer {
    total: Duration,
    since: Option<Instant>,
    stopped: bool,
}

impl Timer {
    fn elapsed(&self) -> Duration {
        self.total + self.since.map_or(Duration::ZERO, |s| s.elapsed())
    }

    fn run(&mut self, on: bool) {
        if self.stopped {
            return;
        }
        match (on, self.since) {
            (true, None) => self.since = Some(Instant::now()),
            (false, Some(s)) => {
                self.total += s.elapsed();
                self.since = None;
            }
            _ => {}
        }
    }

    fn reset(&mut self, total: Duration) {
        *self = Timer {
            total,
            ..Default::default()
        };
    }

    fn stop(&mut self) {
        self.run(false);
        self.stopped = true;
    }
}

pub struct Window {
    pub window: adw::ApplicationWindow,
    title: adw::WindowTitle,
    hint_label: gtk::Label,
    hint_button: gtk::Button,
    hint_badge: gtk::Label,
    lower: gtk::Stack,
    chooser_heading: gtk::Label,
    chooser_body: gtk::Label,
    chooser_buttons: Vec<(usize, gtk::Button)>,
    stage: crate::stage::Stage,
    board: Rc<BoardView>,
    game: RefCell<Game>,
    settings: RefCell<Settings>,
    progress: RefCell<Progress>,
    timer: RefCell<Timer>,
    settle: RefCell<Option<glib::SourceId>>,
    solved: std::cell::Cell<bool>,
    awaiting: std::cell::Cell<bool>,
}

fn icon_button(icon: &str, tooltip: &str, action: &str) -> gtk::Button {
    let b = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .action_name(action)
        .build();
    b.add_css_class("flat");
    b.add_css_class("bar-button");
    b.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    b
}

fn main_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    let game = gio::Menu::new();
    game.append(Some("_New Puzzle"), Some("win.new-puzzle"));
    game.append(Some("_Play Seed…"), Some("win.play-seed"));
    game.append(Some("Puzzle _Info"), Some("win.puzzle-info"));
    menu.append_section(None, &game);
    let help = gio::Menu::new();
    help.append(Some("_Preferences"), Some("win.preferences"));
    help.append(Some("_How to Play"), Some("win.help"));
    help.append(Some("_Keyboard Shortcuts"), Some("win.shortcuts"));
    help.append(Some("_About Islands"), Some("win.about"));
    menu.append_section(None, &help);
    menu
}

fn random_u64() -> u64 {
    (u64::from(glib::random_int()) << 32) | u64::from(glib::random_int())
}

impl Window {
    pub fn new(app: &adw::Application) -> Rc<Self> {
        let settings = Settings::load();
        let progress = Progress::load();
        let saved = storage::load_current();
        let restored = saved
            .as_ref()
            .and_then(|s| Game::restore(s).map(|g| (g, s.elapsed_ms)));
        let awaiting = restored.is_none();
        let (game, elapsed) = match restored {
            Some((g, ms)) => (g, Duration::from_millis(ms)),
            None => (Self::fresh_game(settings.size, &progress), Duration::ZERO),
        };

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Islands")
            .default_width(settings.window_width)
            .default_height(settings.window_height)
            .width_request(360)
            .height_request(294)
            .maximized(settings.maximized)
            .build();

        let title = adw::WindowTitle::new("Islands", "");
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        let menu = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(&main_menu())
            .primary(true)
            .tooltip_text("Main Menu")
            .build();
        header.pack_end(&menu);

        let board = BoardView::new();
        let hint_label = gtk::Label::builder()
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .justify(gtk::Justification::Center)
            .valign(gtk::Align::Start)
            .hexpand(true)
            .build();
        let hint_area = gtk::Box::builder()
            .height_request(52)
            .margin_bottom(6)
            .margin_start(18)
            .margin_end(18)
            .accessible_role(gtk::AccessibleRole::Status)
            .build();
        hint_area.append(&hint_label);
        let chooser_heading = gtk::Label::builder()
            .css_classes(["title-3", "stage-heading"])
            .valign(gtk::Align::End)
            .build();
        let chooser_body = gtk::Label::builder()
            .wrap(true)
            .justify(gtk::Justification::Center)
            .css_classes(["dim-label"])
            .build();
        let buttons_box = gtk::Box::builder()
            .spacing(8)
            .halign(gtk::Align::Center)
            .homogeneous(true)
            .build();
        let chooser_buttons: Vec<(usize, gtk::Button)> = SIZES
            .into_iter()
            .map(|n| {
                let b = gtk::Button::builder()
                    .label(format!("{n}×{n}"))
                    .css_classes(["pill"])
                    .build();
                buttons_box.append(&b);
                (n, b)
            })
            .collect();
        let chooser = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_start(18)
            .margin_end(18)
            .margin_bottom(12)
            .valign(gtk::Align::Start)
            .build();
        chooser.append(&chooser_body);
        chooser.append(&buttons_box);
        let lower = gtk::Stack::builder()
            .vhomogeneous(true)
            .margin_top(20)
            .transition_type(gtk::StackTransitionType::Crossfade)
            .build();
        lower.add_named(&hint_area, Some("hint"));
        lower.add_named(&chooser, Some("choose"));
        let stage = crate::stage::Stage::new(&chooser_heading, &board.widget, &lower);

        let bar = gtk::CenterBox::new();
        let left = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        left.append(&icon_button("edit-undo-symbolic", "Undo", "win.undo"));
        left.append(&icon_button("edit-redo-symbolic", "Redo", "win.redo"));
        let right = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let hint_button = icon_button("islands-hint-symbolic", "Hint", "win.hint");
        let hint_badge = gtk::Label::builder()
            .halign(gtk::Align::End)
            .valign(gtk::Align::End)
            .can_target(false)
            .visible(false)
            .css_classes(["count-badge"])
            .build();
        hint_badge.set_accessible_role(gtk::AccessibleRole::Presentation);
        let hint_overlay = gtk::Overlay::builder().child(&hint_button).build();
        hint_overlay.add_overlay(&hint_badge);
        right.append(&hint_overlay);
        right.append(&icon_button(
            "view-refresh-symbolic",
            "Restart",
            "win.restart",
        ));
        bar.set_start_widget(Some(&left));
        bar.set_end_widget(Some(&right));
        bar.set_margin_start(6);
        bar.set_margin_end(6);
        bar.set_margin_top(6);
        bar.set_margin_bottom(6);

        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&stage));
        view.add_bottom_bar(&bar);
        window.set_content(Some(&view));

        let w = Rc::new(Self {
            window,
            title,
            hint_label,
            hint_button,
            hint_badge,
            lower,
            chooser_heading,
            chooser_body,
            chooser_buttons,
            stage,
            board,
            game: RefCell::new(game),
            settings: RefCell::new(settings),
            progress: RefCell::new(progress),
            timer: RefCell::new(Timer::default()),
            settle: RefCell::new(None),
            solved: std::cell::Cell::new(false),
            awaiting: std::cell::Cell::new(awaiting),
        });
        w.timer.borrow_mut().reset(elapsed);
        for (d, b) in &w.chooser_buttons {
            let weak = Rc::downgrade(&w);
            let d = *d;
            b.connect_clicked(move |_| {
                if let Some(w) = weak.upgrade() {
                    w.lower.set_visible_child_name("hint");
                    w.chooser_heading.set_label("");
                    w.new_puzzle(d);
                }
            });
        }
        w.install_actions();
        w.connect_signals();
        w.load_game();
        w
    }

    pub fn present(self: &Rc<Self>) {
        self.window.present();
        self.update_timer();
        if self.awaiting.get() {
            self.show_chooser("New Puzzle", "Choose a size.");
        } else {
            self.show_violations();
        }
    }

    fn show_chooser(&self, heading: &str, body: &str) {
        let current = self.game.borrow().puzzle.n;
        self.chooser_heading.set_label(heading);
        self.chooser_body.set_label(body);
        for (d, b) in &self.chooser_buttons {
            if *d == current {
                b.add_css_class("suggested-action");
            } else {
                b.remove_css_class("suggested-action");
            }
        }
        self.lower.set_visible_child_name("choose");
        if let Some((_, b)) = self.chooser_buttons.iter().find(|(d, _)| *d == current) {
            b.grab_focus();
        }
    }

    fn fresh_game(size: usize, progress: &Progress) -> Game {
        let mut game = Game::new(Seed::new(size, random_u64()));
        for _ in 0..50 {
            if !progress.completed.contains_key(&game.key) {
                break;
            }
            game = Game::new(Seed::new(size, random_u64()));
        }
        game
    }

    fn connect_signals(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.board.connect_action(move |i, a| {
            if let Some(w) = weak.upgrade() {
                w.on_action(i, a);
            }
        });
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            if let Some(w) = weak.upgrade() {
                w.save();
            }
            glib::Propagation::Proceed
        });
        for prop in ["suspended", "visible"] {
            let weak = Rc::downgrade(self);
            self.window.connect_notify_local(Some(prop), move |_, _| {
                if let Some(w) = weak.upgrade() {
                    w.update_timer();
                }
            });
        }
    }

    fn update_timer(&self) {
        let running = self.window.is_visible() && !self.window.is_suspended() && !self.solved.get();
        self.timer.borrow_mut().run(running);
    }

    fn install_actions(self: &Rc<Self>) {
        let add = |name: &str, f: fn(&Rc<Self>)| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(w) = weak.upgrade() {
                    f(&w);
                }
            });
            self.window.add_action(&action);
        };
        add("undo", |w| w.step(|g| g.undo()));
        add("redo", |w| w.step(|g| g.redo()));
        add("restart", |w| {
            if w.game.borrow_mut().restart() {
                w.after_bulk_change();
            }
        });
        add("hint", Self::hint);
        add("new-puzzle", |w| {
            w.awaiting.set(true);
            w.timer.borrow_mut().reset(Duration::ZERO);
            storage::save_current(None);
            w.load_game();
            w.show_chooser("New Puzzle", "Choose a size.");
        });
        add("play-seed", |w| {
            let weak = Rc::downgrade(w);
            dialogs::play_seed(&w.window, move |seed| {
                if let Some(w) = weak.upgrade() {
                    w.start(Game::new(seed), Duration::ZERO);
                }
            });
        });
        add("puzzle-info", |w| {
            dialogs::puzzle_info(&w.window, w.game.borrow().seed)
        });
        add("help", |w| dialogs::how_to_play(&w.window));
        add("preferences", |w| {
            let s = w.settings.borrow().clone();
            let weak = Rc::downgrade(w);
            dialogs::preferences(
                &w.window,
                s.highlight_errors,
                s.auto_twigs,
                move |errors, twigs| {
                    let Some(w) = weak.upgrade() else { return };
                    {
                        let mut s = w.settings.borrow_mut();
                        s.highlight_errors = errors;
                        s.auto_twigs = twigs;
                        s.save();
                    }
                    if w.awaiting.get() || w.solved.get() {
                        return;
                    }
                    w.show_marks();
                    if errors {
                        w.show_violations();
                    } else {
                        w.board.set_dry(Vec::new());
                        let msg = w.hint_label.label();
                        let auto = w.settings.borrow().auto_twigs;
                        if w.game
                            .borrow()
                            .violations(auto)
                            .iter()
                            .any(|v| v.message() == msg)
                        {
                            w.hint_label.set_label("");
                        }
                    }
                },
            );
        });
        add("shortcuts", |w| dialogs::shortcuts(&w.window));
        add("about", |w| dialogs::about(&w.window));
    }

    fn new_puzzle(&self, d: usize) {
        self.settings.borrow_mut().size = d;
        let game = Self::fresh_game(d, &self.progress.borrow());
        self.start(game, Duration::ZERO);
    }

    fn start(&self, game: Game, elapsed: Duration) {
        self.awaiting.set(false);
        *self.game.borrow_mut() = game;
        self.timer.borrow_mut().reset(elapsed);
        self.load_game();
        self.update_timer();
        self.save();
    }

    fn load_game(&self) {
        self.hint_label.set_label("");
        self.cancel_settle();
        {
            let g = self.game.borrow();
            self.board
                .set_puzzle(g.puzzle.n, &g.puzzle.islands, g.seed.value);
            self.stage.set_ratio(self.board.ratio());
        }
        if self.awaiting.get() {
            self.solved.set(true);
            self.board
                .set_marks(&vec![Mark::Empty; self.game.borrow().puzzle.cells()]);
            self.title.set_subtitle("");
            self.refresh_actions();
            self.update_badge();
            return;
        }
        self.solved.set(false);
        let g = self.game.borrow();
        self.board.set_marks(&g.display(self.auto_twigs()));
        self.title.set_subtitle(&format!("{n}×{n}", n = g.puzzle.n));
        drop(g);
        self.refresh_actions();
        self.update_badge();
    }

    fn refresh_actions(&self) {
        let g = self.game.borrow();
        let playing = !self.solved.get();
        let set = |name: &str, on: bool| {
            if let Some(a) = self.window.lookup_action(name) {
                a.downcast::<gio::SimpleAction>().unwrap().set_enabled(on);
            }
        };
        set("undo", playing && g.can_undo());
        set("redo", playing && g.can_redo());
        set("restart", playing && g.can_undo());
        set("hint", playing);
        if !playing {
            self.hint_badge.add_css_class("dimmed");
        } else {
            self.hint_badge.remove_css_class("dimmed");
        }
    }

    fn on_action(self: &Rc<Self>, i: usize, action: Action) {
        if self.solved.get() {
            return;
        }
        let changed = {
            let mut g = self.game.borrow_mut();
            match action {
                Action::Forward => g.cycle(i, false, self.auto_twigs()),
                Action::Backward => g.cycle(i, true, self.auto_twigs()),
                Action::Set(m) => g.set(i, m),
            }
        };
        if changed {
            self.after_change(i);
        }
    }

    fn step(self: &Rc<Self>, f: fn(&mut Game) -> Option<usize>) {
        if self.solved.get() {
            return;
        }
        let cell = f(&mut self.game.borrow_mut());
        if let Some(i) = cell {
            self.after_change(i);
            self.board.focus_cell(i);
        }
    }

    fn after_change(self: &Rc<Self>, _cell: usize) {
        self.hint_label.set_label("");
        self.board.set_hinted(None);
        self.board.set_dry(Vec::new());
        self.show_marks();
        self.refresh_actions();
        if self.game.borrow().is_solved() {
            self.on_solved();
        } else {
            self.schedule_settle();
        }
    }

    fn after_bulk_change(self: &Rc<Self>) {
        self.hint_label.set_label("");
        self.board.set_hinted(None);
        self.board.set_dry(Vec::new());
        self.show_marks();
        self.refresh_actions();
        self.schedule_settle();
    }

    fn cancel_settle(&self) {
        if let Some(id) = self.settle.borrow_mut().take() {
            id.remove();
        }
    }

    fn schedule_settle(self: &Rc<Self>) {
        self.cancel_settle();
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(SETTLE, move || {
            if let Some(w) = weak.upgrade() {
                w.settle.borrow_mut().take();
                w.show_violations();
            }
        });
        *self.settle.borrow_mut() = Some(id);
    }

    fn auto_twigs(&self) -> bool {
        self.settings.borrow().auto_twigs
    }

    fn show_marks(&self) {
        let marks = self.game.borrow().display(self.auto_twigs());
        self.board.set_marks(&marks);
    }

    fn show_violations(&self) {
        if !self.settings.borrow().highlight_errors {
            self.board.set_dry(Vec::new());
            return;
        }
        let auto = self.settings.borrow().auto_twigs;
        let v = self.game.borrow().violations(auto);
        let mut dry: Vec<usize> = v.iter().flat_map(|x| x.cells.iter().copied()).collect();
        dry.sort_unstable();
        dry.dedup();
        self.board.set_dry(dry);
        if let Some(first) = v.first() {
            self.hint_label.set_label(first.message());
        }
    }

    fn hint(self: &Rc<Self>) {
        if self.solved.get() {
            return;
        }
        let (cell, text) = {
            let mut g = self.game.borrow_mut();
            let Some(h) = g.hint() else { return };
            let cell = h.cell();
            g.note_hint(cell);
            (cell, h.explain())
        };
        self.board.set_hinted(Some(cell));
        self.hint_label.set_label(&text);
        self.update_badge();
    }

    fn update_badge(&self) {
        let n = if self.awaiting.get() {
            0
        } else {
            self.game.borrow().hints
        };
        self.hint_badge.set_label(&n.to_string());
        self.hint_badge.set_visible(n > 0);
        let label = if n > 0 {
            format!("Hint, {n} used")
        } else {
            "Hint".to_string()
        };
        self.hint_button
            .update_property(&[gtk::accessible::Property::Label(&label)]);
    }

    fn on_solved(self: &Rc<Self>) {
        self.cancel_settle();
        self.solved.set(true);
        self.timer.borrow_mut().stop();
        self.board.set_dry(Vec::new());
        self.board.set_hinted(None);
        self.hint_label.set_label("");
        self.refresh_actions();
        {
            let g = self.game.borrow();
            let now = glib::DateTime::now_utc().map_or(0, |d| d.to_unix());
            let record = Record {
                seed: g.seed,
                size: g.puzzle.n,
                time_ms: self.timer.borrow().elapsed().as_millis() as u64,
                hints: g.hints,
                completed: now,
            };
            let mut p = self.progress.borrow_mut();
            p.completed.insert(g.key.clone(), record);
            p.save();
        }
        storage::save_current(None);
        let weak = Rc::downgrade(self);
        self.board.pulse(move || {
            let Some(w) = weak.upgrade() else { return };
            w.show_chooser("Solved!", "Choose a size for the next puzzle.");
        });
    }

    fn save(&self) {
        {
            let mut s = self.settings.borrow_mut();
            s.maximized = self.window.is_maximized();
            if !s.maximized {
                s.window_width = self.window.default_width();
                s.window_height = self.window.default_height();
            }
            s.save();
        }
        if self.awaiting.get() {
        } else if self.solved.get() {
            storage::save_current(None);
        } else {
            let ms = self.timer.borrow().elapsed().as_millis() as u64;
            storage::save_current(Some(&self.game.borrow().save(ms)));
        }
    }
}
