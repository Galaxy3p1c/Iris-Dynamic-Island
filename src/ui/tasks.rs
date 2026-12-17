//! To-do list page backed by SQLite.

use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;

use super::icon_button;
use crate::storage::{Storage, Task};

pub struct TasksView {
    pub widget: gtk::Box,
    storage: Rc<Storage>,
    list: gtk::ListBox,
    scrolled: gtk::ScrolledWindow,
    empty: gtk::Label,
    clear: gtk::Button,
}

impl TasksView {
    pub fn new(storage: Rc<Storage>) -> Rc<Self> {
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_top(6)
            .build();

        let entry = gtk::Entry::builder()
            .placeholder_text("Nueva tarea y pulsa Enter…")
            .secondary_icon_name("list-add-symbolic")
            .build();
        entry.add_css_class("task-entry");

        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        list.add_css_class("task-list");

        let empty = gtk::Label::new(Some("Sin tareas por ahora"));
        empty.add_css_class("dim-label");
        empty.set_margin_top(12);
        empty.set_margin_bottom(12);

        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .max_content_height(220)
            .propagate_natural_height(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();

        let clear = gtk::Button::with_label("Limpiar completadas");
        clear.add_css_class("flat");
        clear.add_css_class("island-small-button");
        clear.set_halign(gtk::Align::End);

        widget.append(&entry);
        widget.append(&empty);
        widget.append(&scrolled);
        widget.append(&clear);

        let view = Rc::new(TasksView {
            widget,
            storage,
            list,
            scrolled,
            empty,
            clear,
        });

        let add = {
            let view = Rc::downgrade(&view);
            move |entry: &gtk::Entry| {
                let Some(view) = view.upgrade() else { return };
                let text = entry.text();
                if text.trim().is_empty() {
                    return;
                }
                match view.storage.add_task(&text) {
                    Ok(_) => {
                        entry.set_text("");
                        view.reload();
                    }
                    Err(e) => eprintln!("[iris] failed to add task: {e}"),
                }
            }
        };
        entry.connect_activate(add.clone());
        entry.connect_icon_release(move |entry, _| add(entry));

        view.clear.connect_clicked({
            let view = Rc::downgrade(&view);
            move |_| {
                let Some(view) = view.upgrade() else { return };
                if let Err(e) = view.storage.clear_completed() {
                    eprintln!("[iris] failed to clear tasks: {e}");
                }
                view.reload();
            }
        });

        view.reload();
        view
    }

    pub fn reload(self: &Rc<Self>) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let tasks = self.storage.get_tasks().unwrap_or_else(|e| {
            eprintln!("[iris] failed to load tasks: {e}");
            Vec::new()
        });
        for task in &tasks {
            self.list.append(&self.make_row(task));
        }
        self.empty.set_visible(tasks.is_empty());
        self.scrolled.set_visible(!tasks.is_empty());
        self.update_clear_button();
    }

    fn update_clear_button(&self) {
        let any_done = self
            .storage
            .get_tasks()
            .map(|t| t.iter().any(|t| t.completed))
            .unwrap_or(false);
        self.clear.set_visible(any_done);
    }

    fn make_row(self: &Rc<Self>, task: &Task) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::builder()
            .activatable(false)
            .selectable(false)
            .build();
        let row_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(8)
            .build();

        let check = gtk::CheckButton::builder().active(task.completed).build();
        let label = gtk::Label::builder()
            .label(&task.content)
            .xalign(0.0)
            .hexpand(true)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .build();
        if task.completed {
            label.add_css_class("task-completed");
        }
        let delete = icon_button("user-trash-symbolic", "Borrar tarea");
        delete.add_css_class("task-delete-button");

        row_box.append(&check);
        row_box.append(&label);
        row_box.append(&delete);
        row.set_child(Some(&row_box));

        let id = task.id;
        let weak = Rc::downgrade(self);
        check.connect_toggled(move |check| {
            let Some(view) = weak.upgrade() else { return };
            let done = check.is_active();
            if let Err(e) = view.storage.set_task_completed(id, done) {
                eprintln!("[iris] failed to update task: {e}");
                return;
            }
            if done {
                label.add_css_class("task-completed");
            } else {
                label.remove_css_class("task-completed");
            }
            view.update_clear_button();
        });

        let weak = Rc::downgrade(self);
        delete.connect_clicked(move |_| {
            let Some(view) = weak.upgrade() else { return };
            if let Err(e) = view.storage.delete_task(id) {
                eprintln!("[iris] failed to delete task: {e}");
            }
            view.reload();
        });

        row
    }
}
