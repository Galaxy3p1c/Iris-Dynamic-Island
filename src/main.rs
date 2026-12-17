mod mpris;
mod overlay;
mod storage;
mod ui;
mod volume;

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk4::glib;

pub const APP_ID: &str = "io.github.galaxy3p1c.Iris";

fn main() -> glib::ExitCode {
    gtk4::gio::resources_register_include!("iris.gresource")
        .expect("failed to register bundled resources");

    let app = adw::Application::builder().application_id(APP_ID).build();

    // The application is single-instance: launching it again while it runs
    // toggles the island instead of opening a second one.
    let island: Rc<RefCell<Option<Rc<ui::island::Island>>>> = Rc::default();
    app.connect_activate(move |app| {
        if let Some(existing) = island.borrow().as_ref() {
            existing.toggle();
            return;
        }
        island.replace(Some(ui::island::build(app)));
    });

    app.run()
}
