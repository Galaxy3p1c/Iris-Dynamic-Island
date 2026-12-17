//! File basket page: drop files to stash a copy, drag them back out, open,
//! restore to their original location, or discard.

use std::path::PathBuf;
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use super::icon_button;
use crate::storage::{format_size, BasketItem, Storage};

pub struct BasketView {
    pub widget: gtk::Box,
    storage: Rc<Storage>,
    list: gtk::ListBox,
    scrolled: gtk::ScrolledWindow,
    status: gtk::Label,
}

impl BasketView {
    pub fn new(storage: Rc<Storage>) -> Rc<Self> {
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_top(6)
            .build();

        let drop_area = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .build();
        drop_area.add_css_class("basket-drop-area");
        let icon = gtk::Image::from_icon_name("iris-basket-symbolic");
        icon.set_pixel_size(24);
        let hint = gtk::Label::new(Some("Suelta archivos aquí (o sobre la isla)"));
        drop_area.append(&icon);
        drop_area.append(&hint);

        let add = gtk::Button::with_label("Añadir archivos…");
        add.add_css_class("island-small-button");
        add.set_halign(gtk::Align::Center);

        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        list.add_css_class("basket-list");

        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .max_content_height(200)
            .propagate_natural_height(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();

        let status = gtk::Label::builder()
            .visible(false)
            .wrap(true)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .build();
        status.add_css_class("basket-status");

        widget.append(&drop_area);
        widget.append(&add);
        widget.append(&scrolled);
        widget.append(&status);

        let view = Rc::new(BasketView {
            widget,
            storage,
            list,
            scrolled,
            status,
        });

        add.connect_clicked({
            let weak = Rc::downgrade(&view);
            move |button| {
                let Some(view) = weak.upgrade() else { return };
                view.pick_files(button);
            }
        });

        view.reload();
        view
    }

    fn pick_files(self: &Rc<Self>, button: &gtk::Button) {
        let window = button.root().and_downcast::<gtk::Window>();
        let dialog = gtk::FileDialog::builder()
            .title("Añadir a la cesta")
            .modal(true)
            .build();
        let weak = Rc::downgrade(self);
        dialog.open_multiple(window.as_ref(), gio::Cancellable::NONE, move |result| {
            let (Some(view), Ok(model)) = (weak.upgrade(), result) else { return };
            let paths = (0..model.n_items())
                .filter_map(|i| model.item(i).and_downcast::<gio::File>())
                .filter_map(|f| f.path())
                .collect::<Vec<_>>();
            view.add_paths(&paths);
        });
    }

    pub fn add_paths(self: &Rc<Self>, paths: &[PathBuf]) {
        let mut added = 0;
        for path in paths {
            match self.storage.add_file_to_basket(path) {
                Ok(_) => added += 1,
                Err(e) => self.show_status(&format!("No se pudo añadir {}: {e}", path.display())),
            }
        }
        if added > 0 {
            self.show_status(&format!("{added} elemento(s) guardado(s)"));
        }
        self.reload();
    }

    fn show_status(&self, text: &str) {
        self.status.set_label(text);
        self.status.set_visible(true);
        let status = self.status.downgrade();
        let text = text.to_owned();
        glib::timeout_add_seconds_local_once(4, move || {
            if let Some(status) = status.upgrade() {
                // Only hide if no newer message replaced this one.
                if status.label() == text {
                    status.set_visible(false);
                }
            }
        });
    }

    pub fn reload(self: &Rc<Self>) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let items = self.storage.get_basket_items().unwrap_or_else(|e| {
            eprintln!("[iris] failed to load basket: {e}");
            Vec::new()
        });
        for item in &items {
            self.list.append(&self.make_row(item));
        }
        self.scrolled.set_visible(!items.is_empty());
    }

    fn make_row(self: &Rc<Self>, item: &BasketItem) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::builder()
            .activatable(false)
            .selectable(false)
            .build();
        let row_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .build();

        let file = gio::File::for_path(&item.stored_path);
        let icon = gtk::Image::from_gicon(&icon_for(&item.stored_path));
        icon.set_pixel_size(24);

        let text = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .hexpand(true)
            .valign(gtk::Align::Center)
            .build();
        let name = gtk::Label::builder()
            .label(&item.name)
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .max_width_chars(22)
            .tooltip_text(item.original_path.to_string_lossy())
            .build();
        let size = gtk::Label::builder()
            .label(item.size.map(format_size).unwrap_or_default())
            .xalign(0.0)
            .build();
        size.add_css_class("basket-size");
        text.append(&name);
        text.append(&size);

        let open = icon_button("document-open-symbolic", "Abrir");
        let restore = icon_button("edit-undo-symbolic", "Devolver a su ubicación original");
        let delete = icon_button("user-trash-symbolic", "Quitar de la cesta");
        for b in [&open, &restore, &delete] {
            b.add_css_class("basket-action-button");
        }

        row_box.append(&icon);
        row_box.append(&text);
        row_box.append(&open);
        row_box.append(&restore);
        row_box.append(&delete);
        row.set_child(Some(&row_box));

        // Drag the stashed copy out of the island into any app or folder.
        let drag = gtk::DragSource::new();
        drag.set_actions(gdk::DragAction::COPY);
        let list = gdk::FileList::from_array(std::slice::from_ref(&file));
        drag.set_content(Some(&gdk::ContentProvider::for_value(&list.to_value())));
        let drag_icon = icon.clone();
        drag.connect_drag_begin(move |source, _| {
            let paintable = gtk::WidgetPaintable::new(Some(&drag_icon));
            source.set_icon(Some(&paintable), 0, 0);
        });
        row.add_controller(drag);

        open.connect_clicked(move |button| {
            let window = button.root().and_downcast::<gtk::Window>();
            gtk::FileLauncher::new(Some(&file)).launch(
                window.as_ref(),
                gio::Cancellable::NONE,
                |res| {
                    if let Err(e) = res {
                        eprintln!("[iris] could not open file: {e}");
                    }
                },
            );
        });

        let id = item.id;
        let weak = Rc::downgrade(self);
        restore.connect_clicked(move |_| {
            let Some(view) = weak.upgrade() else { return };
            match view.storage.restore_file_from_basket(id) {
                Ok(dest) => view.show_status(&format!("Devuelto a {}", dest.display())),
                Err(e) => view.show_status(&format!("No se pudo devolver: {e}")),
            }
            view.reload();
        });

        let weak = Rc::downgrade(self);
        delete.connect_clicked(move |_| {
            let Some(view) = weak.upgrade() else { return };
            if let Err(e) = view.storage.remove_file_from_basket(id) {
                view.show_status(&format!("No se pudo quitar: {e}"));
            }
            view.reload();
        });

        row
    }
}

fn icon_for(path: &std::path::Path) -> gio::Icon {
    if path.is_dir() {
        return gio::ThemedIcon::new("folder-symbolic").upcast();
    }
    let (content_type, _) = gio::content_type_guess(Some(path), &[]);
    gio::content_type_get_symbolic_icon(&content_type)
}
