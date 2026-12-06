use adw::prelude::*;
use islands::core::generator::Seed;

pub fn play_seed(parent: &impl IsA<gtk::Widget>, play: impl Fn(Seed) + 'static) {
    let entry = gtk::Entry::builder()
        .placeholder_text("1-6-0123456789abcdef")
        .activates_default(true)
        .build();
    entry.update_property(&[gtk::accessible::Property::Label("Seed")]);
    let dialog = adw::AlertDialog::builder()
        .heading("Play Seed")
        .body("Enter a puzzle seed.")
        .extra_child(&entry)
        .close_response("cancel")
        .default_response("play")
        .build();
    dialog.add_response("cancel", "_Cancel");
    dialog.add_response("play", "_Play");
    dialog.set_response_appearance("play", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("play", false);
    let d = dialog.downgrade();
    entry.connect_changed(move |e| {
        if let Some(d) = d.upgrade() {
            d.set_response_enabled("play", e.text().parse::<Seed>().is_ok());
        }
    });
    let e = entry.clone();
    dialog.connect_response(Some("play"), move |_, _| {
        if let Ok(seed) = e.text().parse() {
            play(seed);
        }
    });
    dialog.present(Some(parent));
    entry.grab_focus();
}

pub fn puzzle_info(parent: &impl IsA<gtk::Widget>, seed: Seed) {
    let label = gtk::Label::builder()
        .label(seed.to_string())
        .selectable(true)
        .css_classes(["monospace", "title-4"])
        .build();
    let dialog = adw::AlertDialog::builder()
        .heading("Puzzle Info")
        .body(format!(
            "{n}×{n} puzzle. Share this seed to let someone play the same puzzle.",
            n = seed.n
        ))
        .extra_child(&label)
        .close_response("close")
        .build();
    dialog.add_response("close", "_Close");
    dialog.add_response("copy", "C_opy Seed");
    let parent_widget = parent.clone().upcast::<gtk::Widget>();
    dialog.connect_response(Some("copy"), move |_, _| {
        parent_widget.clipboard().set_text(&seed.to_string());
    });
    dialog.present(Some(parent));
}

pub fn how_to_play(parent: &impl IsA<gtk::Widget>) {
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_start(18)
        .margin_end(18)
        .margin_top(6)
        .margin_bottom(24)
        .build();
    let para = |text: &str| {
        gtk::Label::builder()
            .label(text)
            .wrap(true)
            .xalign(0.0)
            .build()
    };
    content.append(&para(
        "Put one tortoise on every island. Tap a block to cycle it through twigs, a tortoise, and empty.",
    ));
    let legend = gtk::Box::builder()
        .spacing(24)
        .halign(gtk::Align::Center)
        .build();
    for (tortoise, name) in [(false, "Twigs"), (true, "Tortoise")] {
        let item = gtk::Box::builder().spacing(8).build();
        item.append(&crate::rich::image(tortoise, 36));
        item.append(&gtk::Label::new(Some(name)));
        legend.append(&item);
    }
    content.append(&legend);
    for text in [
        "Every row and every column holds exactly one tortoise.",
        "Every island holds exactly one tortoise.",
        "Tortoises cannot occupy neighboring blocks, not even diagonally.",
        "Use twigs to mark blocks where a tortoise can’t go.",
        "Every puzzle has exactly one solution, and each step can be worked out from what is already on the board, so no guessing is needed.",
    ] {
        content.append(&para(text));
    }
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&content)
        .build();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&scroller));
    let dialog = adw::Dialog::builder()
        .title("How to Play")
        .content_width(420)
        .child(&view)
        .build();
    dialog.present(Some(parent));
}

pub fn preferences(
    parent: &impl IsA<gtk::Widget>,
    errors: bool,
    twigs: bool,
    changed: impl Fn(bool, bool) + 'static,
) {
    let highlight = adw::SwitchRow::builder()
        .title("Highlight errors")
        .subtitle("Dry out the grass where a rule is broken")
        .active(errors)
        .build();
    let place = adw::SwitchRow::builder()
        .title("Place twigs automatically")
        .subtitle("Mark every block a tortoise rules out")
        .active(twigs)
        .build();
    let group = adw::PreferencesGroup::new();
    group.add(&highlight);
    group.add(&place);
    let page = adw::PreferencesPage::new();
    page.add(&group);
    let dialog = adw::PreferencesDialog::new();
    dialog.add(&page);
    let changed = std::rc::Rc::new(changed);
    for row in [&highlight, &place] {
        let (h, p, f) = (highlight.clone(), place.clone(), changed.clone());
        row.connect_active_notify(move |_| f(h.is_active(), p.is_active()));
    }
    dialog.present(Some(parent));
}

pub fn about(parent: &impl IsA<gtk::Widget>) {
    let about = adw::AboutDialog::builder()
        .application_name("Islands")
        .application_icon(crate::APP_ID)
        .developer_name("Islands Contributors")
        .version(env!("CARGO_PKG_VERSION"))
        .website("https://dev.dunevent.net/aj/Islands")
        .issue_url("https://dev.dunevent.net/aj/Islands/issues")
        .license_type(gtk::License::Gpl30)
        .copyright("© 2026 Islands Contributors")
        .build();
    about.add_link("Donate", "https://dunevent.net/donate");
    about.present(Some(parent));
}

pub fn shortcuts(parent: &impl IsA<gtk::Window>) {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<interface>
  <object class="GtkShortcutsWindow" id="shortcuts">
    <property name="modal">true</property>
    <child>
      <object class="GtkShortcutsSection">
        <child>
          <object class="GtkShortcutsGroup">
            <property name="title">Board</property>
            <child><object class="GtkShortcutsShortcut"><property name="title">Move between blocks</property><property name="accelerator">Left Right Up Down</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Cycle the block</property><property name="accelerator">space Return</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Place a tortoise</property><property name="accelerator">t</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Place twigs</property><property name="accelerator">x</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Clear the block</property><property name="accelerator">BackSpace Delete</property></object></child>
          </object>
        </child>
        <child>
          <object class="GtkShortcutsGroup">
            <property name="title">Game</property>
            <child><object class="GtkShortcutsShortcut"><property name="title">Undo</property><property name="accelerator">&lt;Control&gt;z</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Redo</property><property name="accelerator">&lt;Control&gt;&lt;Shift&gt;z</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Hint</property><property name="accelerator">&lt;Control&gt;h</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Restart</property><property name="accelerator">&lt;Control&gt;r</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">New puzzle</property><property name="accelerator">&lt;Control&gt;n</property></object></child>
          </object>
        </child>
        <child>
          <object class="GtkShortcutsGroup">
            <property name="title">General</property>
            <child><object class="GtkShortcutsShortcut"><property name="title">Preferences</property><property name="accelerator">&lt;Control&gt;comma</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">How to play</property><property name="accelerator">F1</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Keyboard shortcuts</property><property name="accelerator">&lt;Control&gt;question</property></object></child>
            <child><object class="GtkShortcutsShortcut"><property name="title">Quit</property><property name="accelerator">&lt;Control&gt;q</property></object></child>
          </object>
        </child>
      </object>
    </child>
  </object>
</interface>"#;
    let builder = gtk::Builder::from_string(xml);
    let w: gtk::ShortcutsWindow = builder.object("shortcuts").unwrap();
    w.set_transient_for(Some(parent));
    w.present();
}
