mod mpris;
mod overlay;
mod storage;
mod ui;
mod volume;

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk4::{gio, glib};

pub const APP_ID: &str = "io.github.galaxy3p1c.Iris";

const USAGE: &str = "\
Uso: iris [MÓDULO]

Sin argumentos abre Iris o, si ya está abierta, expande o contrae la isla.

Módulos:
  musica   abre la isla en Música
  tareas   abre la isla en Tareas
  cesta    abre la isla en la Cesta
";

/// Maps a command-line argument to the internal page name.
fn page_from_arg(arg: &str) -> Option<&'static str> {
    match arg.to_lowercase().as_str() {
        "musica" | "música" | "music" | "media" => Some("media"),
        "tareas" | "tasks" => Some("tasks"),
        "cesta" | "basket" => Some("basket"),
        _ => None,
    }
}

type SharedIsland = Rc<RefCell<Option<Rc<ui::island::Island>>>>;

/// Returns the island, building it on first use.
fn island(app: &adw::Application, shared: &SharedIsland) -> Rc<ui::island::Island> {
    if let Some(existing) = shared.borrow().as_ref() {
        return existing.clone();
    }
    let built = ui::island::build(app);
    shared.replace(Some(built.clone()));
    built
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let page = match args.get(1).map(String::as_str) {
        None => None,
        Some("-h" | "--help") => {
            print!("{USAGE}");
            return glib::ExitCode::SUCCESS;
        }
        Some(arg) => match page_from_arg(arg) {
            Some(page) => Some(page),
            None => {
                eprint!("Módulo desconocido: {arg}\n\n{USAGE}");
                return glib::ExitCode::FAILURE;
            }
        },
    };

    gio::resources_register_include!("iris.gresource")
        .expect("failed to register bundled resources");

    let app = adw::Application::builder().application_id(APP_ID).build();
    let shared: SharedIsland = Rc::default();

    // `app.show-page("tasks")` opens the island on a module. Running
    // `iris tareas` while Iris is open calls it on the running instance.
    let show_page = gio::SimpleAction::new("show-page", Some(glib::VariantTy::STRING));
    show_page.connect_activate({
        let app = app.downgrade();
        let shared = shared.clone();
        move |_, param| {
            let (Some(app), Some(page)) = (app.upgrade(), param.and_then(|p| p.str())) else {
                return;
            };
            island(&app, &shared).show_page(page);
        }
    });
    app.add_action(&show_page);

    // Plain `iris`: the app is single-instance, so launching it again while
    // it runs toggles the island instead of opening a second one. When this
    // is the first instance and a module was requested, open it instead.
    let initial_page = Rc::new(std::cell::Cell::new(None::<&'static str>));
    app.connect_activate({
        let shared = shared.clone();
        let initial_page = initial_page.clone();
        move |app| {
            if let Some(page) = initial_page.take() {
                island(app, &shared).show_page(page);
                return;
            }
            if let Some(existing) = shared.borrow().as_ref() {
                existing.toggle();
                return;
            }
            island(app, &shared);
        }
    });

    if let Some(page) = page {
        if let Err(e) = app.register(gio::Cancellable::NONE) {
            eprintln!("[iris] could not register the application: {e}");
            return glib::ExitCode::FAILURE;
        }
        if app.is_remote() {
            // Iris is already running: ask it to show the module.
            app.activate_action("show-page", Some(&page.to_variant()));
            // Make sure the call reached the bus, then leave without tearing
            // down the registered GApplication (which only logs a warning).
            if let Some(conn) = app.dbus_connection() {
                let _ = conn.flush_sync(gio::Cancellable::NONE);
            }
            std::process::exit(0);
        }
        initial_page.set(Some(page));
    }

    app.run_with_args(&args[..1])
}

#[cfg(test)]
mod tests {
    use super::page_from_arg;

    #[test]
    fn module_arguments() {
        assert_eq!(page_from_arg("tareas"), Some("tasks"));
        assert_eq!(page_from_arg("Música"), Some("media"));
        assert_eq!(page_from_arg("cesta"), Some("basket"));
        assert_eq!(page_from_arg("otra"), None);
    }
}
