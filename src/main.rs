mod board;
mod dialogs;
mod paint;
mod rich;
mod stage;
mod storage;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

pub const APP_ID: &str = "net.dunevent.Islands";

fn main() -> glib::ExitCode {
    gio::resources_register_include!("islands.gresource").expect("failed to register resources");
    glib::set_application_name("Islands");
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .resource_base_path("/net/dunevent/Islands")
        .build();
    let main_window: Rc<RefCell<Option<Rc<window::Window>>>> = Rc::default();
    let holder = main_window.clone();
    app.connect_activate(move |app| {
        if let Some(w) = holder.borrow().as_ref() {
            w.window.present();
            return;
        }
        let w = window::Window::new(app);
        w.present();
        *holder.borrow_mut() = Some(w);
    });
    let quit = gio::SimpleAction::new("quit", None);
    let weak_app = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = weak_app.upgrade() {
            for w in app.windows() {
                w.close();
            }
        }
    });
    app.add_action(&quit);
    for (action, accels) in [
        ("app.quit", &["<Control>q"][..]),
        ("win.undo", &["<Control>z"]),
        ("win.redo", &["<Control><Shift>z", "<Control>y"]),
        ("win.hint", &["<Control>h"]),
        ("win.restart", &["<Control>r"]),
        ("win.new-puzzle", &["<Control>n"]),
        ("win.help", &["F1"]),
        ("win.preferences", &["<Control>comma"]),
        ("win.shortcuts", &["<Control>question"]),
        ("window.close", &["<Control>w"]),
    ] {
        app.set_accels_for_action(action, accels);
    }
    app.run()
}
