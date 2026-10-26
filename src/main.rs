use adw::{Application, ApplicationWindow};
use adw::prelude::*;
use gtk4::{
    Box, Orientation, Revealer, RevealerTransitionType, Label, Button, Entry,
    CheckButton, ListBox, ListBoxRow, ScrolledWindow, Stack, StackSwitcher,
    GestureClick, FileDialog, gdk,
};
use gio::Cancellable;
use std::rc::Rc;
use std::cell::RefCell;
use glib::clone;

mod overlay;
mod mpris;
mod storage;
mod ui;

use storage::Storage;
use mpris::MediaClient;

fn main() {
    let app = Application::builder()
        .application_id("com.macdock.island")
        .build();

    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("MacDock Island")
        .build();

    overlay::setup_overlay(&window);
    ui::apply_styles();

    let main_box = Box::builder()
        .orientation(Orientation::Vertical)
        .valign(gtk4::Align::Start)
        .halign(gtk4::Align::Center)
        .width_request(360)
        .build();

    let revealer = Revealer::builder()
        .transition_type(RevealerTransitionType::SlideDown)
        .transition_duration(300)
        .build();

    let expanded_view = create_expanded_view(&window);
    revealer.set_child(Some(&expanded_view));

    let pill = create_pill();
    let revealer_rc = Rc::new(RefCell::new(revealer));
    let gesture = GestureClick::new();
    gesture.connect_released(clone!(#[strong] revealer_rc, move |_, _, _, _| {
        let rev = revealer_rc.borrow();
        rev.set_reveal_child(!rev.reveals_child());
    }));
    pill.add_controller(gesture);

    main_box.append(&pill);
    main_box.append(&revealer_rc.borrow().clone());

    window.set_child(Some(&main_box));
    window.present();

    glib::spawn_future_local(async move {
        match MediaClient::new().await {
            Ok(client) => {
                println!("MPRIS client initialized.");
                let _ = client;
            }
            Err(e) => eprintln!("Failed to initialize MPRIS client: {}", e),
        }
    });
}

fn create_pill() -> Box {
    let pill = Box::builder()
        .orientation(Orientation::Horizontal)
        .halign(gtk4::Align::Center)
        .margin_start(10)
        .margin_end(10)
        .margin_top(8)
        .margin_bottom(8)
        .build();
    pill.add_css_class("island-pill");

    let pill_label = Label::new(Some("MacDock"));
    pill_label.add_css_class("island-pill-label");
    pill.append(&pill_label);

    pill
}

fn create_expanded_view(window: &ApplicationWindow) -> Box {
    let container = Box::builder()
        .orientation(Orientation::Vertical)
        .margin_start(12)
        .margin_end(12)
        .margin_bottom(12)
        .build();
    container.add_css_class("island-expanded");

    let stack = Stack::builder()
        .transition_type(gtk4::StackTransitionType::SlideLeftRight)
        .transition_duration(250)
        .build();

    stack.add_titled(&create_media_widget(), Some("media"), "🎵 Media");
    stack.add_titled(&create_tasks_widget(), Some("tasks"), "📝 Tasks");
    stack.add_titled(&create_basket_widget(window), Some("basket"), "📁 Basket");

    let switcher = StackSwitcher::builder()
        .stack(&stack)
        .halign(gtk4::Align::Center)
        .margin_bottom(10)
        .build();

    container.append(&switcher);
    container.append(&stack);

    container
}

fn create_media_widget() -> Box {
    let box_widget = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .margin_top(10)
        .margin_bottom(10)
        .build();

    let title_label = Label::builder()
        .label("No media playing")
        .wrap(true)
        .max_width_chars(30)
        .build();
    title_label.add_css_class("media-title");

    let artist_label = Label::builder()
        .label("—")
        .build();
    artist_label.add_css_class("media-artist");

    // Poll MPRIS metadata every 2 seconds
    glib::spawn_future_local(clone!(#[strong] title_label, #[strong] artist_label, async move {
        loop {
            if let Ok(client) = MediaClient::new().await {
                match client.get_current_metadata().await {
                    Ok((title, artist)) => {
                        title_label.set_label(title.as_deref().unwrap_or("No media playing"));
                        artist_label.set_label(artist.as_deref().unwrap_or("—"));
                    }
                    Err(e) => eprintln!("Failed to fetch media metadata: {}", e),
                }
            }
            glib::timeout_future_seconds(2).await;
        }
    }));

    let controls = Box::builder()
        .orientation(Orientation::Horizontal)
        .halign(gtk4::Align::Center)
        .spacing(12)
        .build();

    let btn_prev = Button::with_label("⏮");
    let btn_pause = Button::with_label("⏸");
    let btn_next = Button::with_label("⏭");

    for btn in [&btn_prev, &btn_pause, &btn_next] {
        btn.add_css_class("media-control-button");
    }

    btn_prev.connect_clicked(|_| {
        glib::spawn_future_local(async {
            if let Ok(client) = MediaClient::new().await {
                let _ = client.control_playback("Previous").await;
            }
        });
    });

    btn_pause.connect_clicked(|_| {
        glib::spawn_future_local(async {
            if let Ok(client) = MediaClient::new().await {
                let _ = client.control_playback("PlayPause").await;
            }
        });
    });

    btn_next.connect_clicked(|_| {
        glib::spawn_future_local(async {
            if let Ok(client) = MediaClient::new().await {
                let _ = client.control_playback("Next").await;
            }
        });
    });

    controls.append(&btn_prev);
    controls.append(&btn_pause);
    controls.append(&btn_next);

    box_widget.append(&title_label);
    box_widget.append(&artist_label);
    box_widget.append(&controls);

    box_widget
}

fn create_tasks_widget() -> Box {
    let container = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .margin_top(6)
        .margin_bottom(6)
        .build();

    let storage = Rc::new(RefCell::new(
        Storage::new().expect("Failed to initialize storage")
    ));

    let entry = Entry::builder()
        .placeholder_text("Add a task...")
        .build();
    entry.add_css_class("task-entry");

    let list_box = ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .build();
    list_box.add_css_class("task-list");

    let scrolled = ScrolledWindow::builder()
        .child(&list_box)
        .max_content_height(220)
        .propagate_natural_height(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();

    let load_tasks: Rc<dyn Fn()> = Rc::new(clone!(#[strong] storage, #[strong] list_box, move || {
        while let Some(child) = list_box.first_child() {
            list_box.remove(&child);
        }

        match storage.borrow().get_tasks() {
            Ok(tasks) => {
                for (id, content, completed) in tasks {
                    let row = ListBoxRow::builder()
                        .activatable(false)
                        .selectable(false)
                        .build();

                    let row_box = Box::builder()
                        .orientation(Orientation::Horizontal)
                        .spacing(8)
                        .build();

                    let check = CheckButton::builder()
                        .active(completed)
                        .build();

                    let label = Label::builder()
                        .label(&content)
                        .halign(gtk4::Align::Start)
                        .hexpand(true)
                        .build();
                    if completed {
                        label.add_css_class("task-completed");
                    }

                    let delete_btn = Button::with_label("🗑");
                    delete_btn.add_css_class("task-delete-button");

                    row_box.append(&check);
                    row_box.append(&label);
                    row_box.append(&delete_btn);
                    row.set_child(Some(&row_box));

                    let storage_toggle = storage.clone();
                    let label_toggle = label.clone();
                    check.connect_toggled(move |chk| {
                        let completed = chk.is_active();
                        let _ = storage_toggle.borrow().toggle_task(id, completed);
                        if completed {
                            label_toggle.add_css_class("task-completed");
                        } else {
                            label_toggle.remove_css_class("task-completed");
                        }
                    });

                    let storage_delete = storage.clone();
                    let row_delete = row.clone();
                    delete_btn.connect_clicked(clone!(#[strong] list_box, #[strong] row_delete, move |_| {
                        let _ = storage_delete.borrow().delete_task(id);
                        list_box.remove(&row_delete);
                    }));

                    list_box.append(&row);
                }
            }
            Err(e) => eprintln!("Failed to load tasks: {}", e),
        }
    }));

    load_tasks();

    let load_tasks_entry = load_tasks.clone();
    entry.connect_activate(move |e| {
        let text = e.text().to_string();
        if text.trim().is_empty() {
            return;
        }
        let _ = storage.borrow().add_task(&text);
        e.set_text("");
        load_tasks_entry();
    });

    container.append(&entry);
    container.append(&scrolled);

    container
}

fn create_basket_widget(window: &ApplicationWindow) -> Box {
    let container = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .margin_top(6)
        .margin_bottom(6)
        .build();

    let storage = Rc::new(RefCell::new(
        Storage::new().expect("Failed to initialize storage")
    ));

    let drop_box = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(6)
        .build();
    drop_box.add_css_class("basket-drop-area");

    let drop_label = Label::new(Some("Drop files here"));
    drop_box.append(&drop_label);

    let list_box = ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .build();
    list_box.add_css_class("basket-list");

    let scrolled = ScrolledWindow::builder()
        .child(&list_box)
        .max_content_height(180)
        .propagate_natural_height(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();

    let load_basket: Rc<dyn Fn()> = Rc::new(clone!(#[strong] storage, #[strong] list_box, move || {
        while let Some(child) = list_box.first_child() {
            list_box.remove(&child);
        }

        match storage.borrow().get_basket_items() {
            Ok(items) => {
                for (id, original_name, _) in items {
                    let row = ListBoxRow::builder()
                        .activatable(false)
                        .selectable(false)
                        .build();

                    let row_box = Box::builder()
                        .orientation(Orientation::Horizontal)
                        .spacing(8)
                        .build();

                    let label = Label::builder()
                        .label(&original_name)
                        .halign(gtk4::Align::Start)
                        .hexpand(true)
                        .ellipsize(gtk4::pango::EllipsizeMode::End)
                        .max_width_chars(24)
                        .build();

                    let restore_btn = Button::with_label("↩");
                    restore_btn.add_css_class("basket-action-button");

                    let delete_btn = Button::with_label("🗑");
                    delete_btn.add_css_class("basket-action-button");

                    row_box.append(&label);
                    row_box.append(&restore_btn);
                    row_box.append(&delete_btn);
                    row.set_child(Some(&row_box));

                    let storage_restore = storage.clone();
                    let row_restore = row.clone();
                    restore_btn.connect_clicked(clone!(#[strong] list_box, #[strong] row_restore, move |_| {
                        if let Err(e) = storage_restore.borrow().restore_file_from_basket(id) {
                            eprintln!("Failed to restore file: {}", e);
                        }
                        list_box.remove(&row_restore);
                    }));

                    let storage_delete = storage.clone();
                    let row_delete = row.clone();
                    delete_btn.connect_clicked(clone!(#[strong] list_box, #[strong] row_delete, move |_| {
                        if let Err(e) = storage_delete.borrow().remove_file_from_basket(id) {
                            eprintln!("Failed to remove file: {}", e);
                        }
                        list_box.remove(&row_delete);
                    }));

                    list_box.append(&row);
                }
            }
            Err(e) => eprintln!("Failed to load basket items: {}", e),
        }
    }));

    let drop_target = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let load_basket_drop = load_basket.clone();
    drop_target.connect_drop(clone!(#[strong] storage, #[strong] load_basket_drop, move |_, value, _, _| {
        if let Ok(file_list) = value.get::<gdk::FileList>() {
            for file in file_list.files() {
                if let Some(path) = file.path() {
                    if let Err(e) = storage.borrow().add_file_to_basket(&path) {
                        eprintln!("Failed to add file to basket: {}", e);
                    }
                }
            }
        }
        load_basket_drop();
        true
    }));
    drop_box.add_controller(drop_target);

    load_basket();

    let window_weak = window.downgrade();
    let load_basket_btn = load_basket.clone();
    let add_btn = Button::with_label("Add File");
    add_btn.connect_clicked(move |_| {
        let Some(win) = window_weak.upgrade() else { return };
        let dialog = FileDialog::builder()
            .title("Select file to stash")
            .build();

        dialog.open(
            Some(&win),
            Cancellable::NONE,
            clone!(#[strong] storage, #[strong] load_basket_btn, move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        if let Err(e) = storage.borrow().add_file_to_basket(&path) {
                            eprintln!("Failed to add file: {}", e);
                        }
                        load_basket_btn();
                    }
                }
            }),
        );
    });

    container.append(&drop_box);
    container.append(&add_btn);
    container.append(&scrolled);

    container
}
