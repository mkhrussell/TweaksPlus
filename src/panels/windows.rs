//! Windows panel: titlebar actions and buttons, window behaviour and focus.

use std::{cell::Cell, rc::Rc};

use crate::{panel::Panel, settings::rows};
use gio::prelude::*;
use glib::clone;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

const WM: &str = "org.gnome.desktop.wm.preferences";

pub fn build() -> Panel {
    let page = adw::PreferencesPage::builder().title("Windows").build();

    let actions = adw::PreferencesGroup::builder().title("Titlebar Actions").build();
    for (key, title) in [
        ("action-double-click-titlebar", "Double-Click"),
        ("action-middle-click-titlebar", "Middle-Click"),
        ("action-right-click-titlebar", "Secondary-Click"),
    ] {
        actions.add(&rows::combo(
            WM,
            key,
            title,
            None,
            &[
                ("none", "None"),
                ("toggle-shade", "Toggle Shade"),
                ("toggle-maximize", "Toggle Maximize"),
                ("toggle-maximize-horizontally", "Toggle Maximize Horizontally"),
                ("toggle-maximize-vertically", "Toggle Maximize Vertically"),
                ("minimize", "Minimize"),
                ("lower", "Lower"),
                ("menu", "Menu"),
            ],
        ));
    }

    let buttons = adw::PreferencesGroup::builder().title("Titlebar Buttons").build();
    if let Some(settings) = crate::settings::settings_for(WM, "button-layout") {
        buttons.add(&button_switch(&settings, "maximize", "Maximize"));
        buttons.add(&button_switch(&settings, "minimize", "Minimize"));
        buttons.add(&placement_row(&settings));
    }

    let behaviour = adw::PreferencesGroup::builder().title("Click Actions").build();
    behaviour.add(&rows::switch(
        "org.gnome.mutter",
        "attach-modal-dialogs",
        "Attach Modal Dialogs",
        Some("Keep dialogs attached to their parent window"),
    ));
    behaviour.add(&rows::switch(
        "org.gnome.mutter",
        "center-new-windows",
        "Center New Windows",
        None,
    ));
    behaviour.add(&rows::combo(
        WM,
        "mouse-button-modifier",
        "Window Action Key",
        None,
        &[
            ("disabled", "Disabled"),
            ("<Alt>", "Alt"),
            ("<Super>", "Super"),
        ],
    ));
    behaviour.add(&rows::switch(
        WM,
        "resize-with-right-button",
        "Resize with Secondary-Click",
        None,
    ));

    let focus = adw::PreferencesGroup::builder()
        .title("Window Focus")
        .description("Which window becomes active when you point or click")
        .build();
    focus.add(&rows::choice_buttons(
        WM,
        "focus-mode",
        "Focus Mode",
        &[
            ("click", "Click"),
            ("sloppy", "Hover"),
            ("mouse", "Follows Mouse"),
        ],
    ));

    let raise = rows::switch(
        WM,
        "auto-raise",
        "Raise Windows When Focused",
        Some("Only available with hover or follow-mouse focus"),
    );
    if let Some(focus_settings) = crate::settings::settings_for(WM, "focus-mode") {
        let sync_sensitivity = clone!(#[weak] raise, move |settings: &gio::Settings| {
            let mode = settings.string("focus-mode");
            raise.set_sensitive(mode.as_str() != "click");
        });
        sync_sensitivity(&focus_settings);
        focus_settings.connect_changed(Some("focus-mode"), move |settings, _| {
            sync_sensitivity(settings);
        });
    }
    focus.add(&raise);

    page.add(&actions);
    page.add(&buttons);
    page.add(&behaviour);
    page.add(&focus);

    Panel {
        id: "windows",
        title: "Windows",
        description: "Titlebars, focus and window behaviour",
        icon: Some("window-new-symbolic"),
        keywords: &[
            "window", "titlebar", "button", "focus", "maximize", "minimize", "modal", "resize",
        ],
        page,
    }
}

// Mutter expects a specific order on each side of the titlebar. The close
// button belongs next to the window edge, while `appmenu` stays near the
// center of the header bar. These lists mirror GNOME Tweaks so switching sides
// produces the familiar layouts `close,minimize,maximize:` and
// `:minimize,maximize,close` (with `appmenu` where it was originally).
const LEFT_ORDER: [&str; 4] = ["close", "minimize", "maximize", "appmenu"];
const RIGHT_ORDER: [&str; 4] = ["appmenu", "minimize", "maximize", "close"];

fn split_layout(layout: &str) -> (Vec<String>, Vec<String>) {
    let (left, right) = layout.split_once(':').unwrap_or((layout, ""));
    let parse = |side: &str| -> Vec<String> {
        side.split(',')
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect()
    };
    (parse(left), parse(right))
}

/// Sorts a side's buttons into the order Mutter expects on that side.
/// Unknown buttons are kept, after the standard ones, in their existing order.
fn sort_side(buttons: &mut [String], to_right: bool) {
    let order = if to_right {
        &RIGHT_ORDER
    } else {
        &LEFT_ORDER
    };
    buttons.sort_by_key(|button| {
        order
            .iter()
            .position(|known| *known == button.as_str())
            .unwrap_or(order.len())
    });
}

fn join_layout(left: &[String], right: &[String]) -> String {
    format!("{}:{}", left.join(","), right.join(","))
}

/// Returns which side holds the window buttons, using `close` as the marker.
/// Layouts without a close button fall back to the populated side.
fn buttons_on_right(layout: &str) -> bool {
    let (left, right) = split_layout(layout);
    if right.iter().any(|value| value == "close") {
        return true;
    }
    if left.iter().any(|value| value == "close") {
        return false;
    }
    if left.is_empty() {
        !right.is_empty()
    } else if right.is_empty() {
        false
    } else {
        right.len() > left.len()
    }
}

fn button_present(layout: &str, button: &str) -> bool {
    let (left, right) = split_layout(layout);
    left.iter().chain(&right).any(|value| value == button)
}

/// Adds or removes a button on its current side, restoring that side's order.
fn with_button(layout: &str, button: &str, present: bool) -> String {
    let (mut left, mut right) = split_layout(layout);
    let to_right = buttons_on_right(layout);
    let target = if to_right { &mut right } else { &mut left };
    if present {
        if !target.iter().any(|value| value == button) {
            target.push(button.to_owned());
        }
    } else {
        target.retain(|value| value != button);
    }
    sort_side(target, to_right);
    join_layout(&left, &right)
}

fn set_button_present(settings: &gio::Settings, button: &str, present: bool) {
    let layout = settings.string("button-layout");
    let _ = settings.set_string("button-layout", &with_button(&layout, button, present));
}

/// Moves the window buttons (the side containing `close`) to the requested
/// side, in that side's order. The other side is left alone: it normally holds
/// the application menu, which belongs opposite the window controls.
/// Returns `None` when the buttons are already on the requested side.
fn with_placement(layout: &str, to_right: bool) -> Option<String> {
    if buttons_on_right(layout) == to_right {
        return None;
    }
    let (left, right) = split_layout(layout);
    if to_right {
        let mut moved = left;
        sort_side(&mut moved, true);
        Some(join_layout(&right, &moved))
    } else {
        let mut moved = right;
        sort_side(&mut moved, false);
        Some(join_layout(&moved, &left))
    }
}

fn button_switch(
    settings: &gio::Settings,
    button: &'static str,
    title: &str,
) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder()
        .title(title)
        .active(button_present(&settings.string("button-layout"), button))
        .build();

    row.connect_active_notify(clone!(#[strong] settings, move |row| {
        set_button_present(&settings, button, row.is_active());
    }));

    settings.connect_changed(
        Some("button-layout"),
        clone!(#[weak] row, move |settings, _| {
            let active = button_present(&settings.string("button-layout"), button);
            if row.is_active() != active {
                row.set_active(active);
            }
        }),
    );

    row
}

fn placement_row(settings: &gio::Settings) -> adw::ActionRow {
    let left = gtk4::ToggleButton::builder().label("Left").build();
    let right = gtk4::ToggleButton::builder().label("Right").build();
    right.set_group(Some(&left));

    let updating = Rc::new(Cell::new(false));
    let sync = clone!(#[weak] left, #[weak] right, #[strong] updating, move |settings: &gio::Settings| {
        let on_right = buttons_on_right(&settings.string("button-layout"));
        if on_right != right.is_active() {
            updating.set(true);
            right.set_active(on_right);
            left.set_active(!on_right);
            updating.set(false);
        }
    });
    sync(settings);
    settings.connect_changed(Some("button-layout"), move |settings, _| sync(settings));

    let move_buttons = clone!(#[strong] settings, move |to_right: bool| {
        let layout = settings.string("button-layout");
        if let Some(new_layout) = with_placement(&layout, to_right) {
            let _ = settings.set_string("button-layout", &new_layout);
        }
    });

    left.connect_toggled(clone!(#[strong] move_buttons, #[strong] updating, move |button| {
        if button.is_active() && !updating.get() {
            move_buttons(false);
        }
    }));
    right.connect_toggled(clone!(#[strong] move_buttons, #[strong] updating, move |button| {
        if button.is_active() && !updating.get() {
            move_buttons(true);
        }
    }));

    let container = gtk4::Box::builder()
        .spacing(0)
        .valign(gtk4::Align::Center)
        .css_classes(["linked"])
        .build();
    container.append(&left);
    container.append(&right);

    let row = adw::ActionRow::builder().title("Placement").build();
    row.add_suffix(&container);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_to_left_uses_close_minimize_maximize_order() {
        // Ubuntu and GNOME's default layout, including the app menu button.
        assert_eq!(
            with_placement("appmenu:minimize,maximize,close", false),
            Some("close,minimize,maximize:appmenu".to_owned())
        );
        assert_eq!(
            with_placement(":minimize,maximize,close", false),
            Some("close,minimize,maximize:".to_owned())
        );
        // A non-canonical order is normalized while moving.
        assert_eq!(
            with_placement("appmenu:maximize,close,minimize", false),
            Some("close,minimize,maximize:appmenu".to_owned())
        );
    }

    #[test]
    fn moving_to_right_uses_minimize_maximize_close_order() {
        assert_eq!(
            with_placement("close,minimize,maximize:appmenu", true),
            Some("appmenu:minimize,maximize,close".to_owned())
        );
        assert_eq!(
            with_placement("close,minimize,maximize:", true),
            Some(":minimize,maximize,close".to_owned())
        );
        assert_eq!(
            with_placement("maximize,close,minimize:", true),
            Some(":minimize,maximize,close".to_owned())
        );
    }

    #[test]
    fn placement_round_trip_restores_both_orders() {
        let right = "appmenu:minimize,maximize,close";
        let left = with_placement(right, false).unwrap();
        assert_eq!(left, "close,minimize,maximize:appmenu");
        assert_eq!(with_placement(&left, true).unwrap(), right);
    }

    #[test]
    fn placement_preserves_optional_buttons() {
        assert_eq!(
            with_placement("appmenu:minimize,close", false),
            Some("close,minimize:appmenu".to_owned())
        );
        assert_eq!(
            with_placement("close,maximize:appmenu", true),
            Some("appmenu:maximize,close".to_owned())
        );
    }

    #[test]
    fn no_op_when_buttons_are_already_on_that_side() {
        assert_eq!(with_placement("appmenu:minimize,maximize,close", true), None);
        assert_eq!(with_placement("close,minimize,maximize:", false), None);
    }

    #[test]
    fn toggling_a_button_keeps_the_side_order() {
        let right = "appmenu:minimize,maximize,close";
        let without_minimize = with_button(right, "minimize", false);
        assert_eq!(without_minimize, "appmenu:maximize,close");
        assert_eq!(with_button(&without_minimize, "minimize", true), right);

        let left = "close,minimize,maximize,appmenu:";
        let without_maximize = with_button(left, "maximize", false);
        assert_eq!(without_maximize, "close,minimize,appmenu:");
        assert_eq!(with_button(&without_maximize, "maximize", true), left);
    }

    #[test]
    fn placement_is_detected_from_close_or_the_populated_side() {
        assert!(buttons_on_right("appmenu:minimize,maximize,close"));
        assert!(!buttons_on_right("close,minimize,maximize:"));
        assert!(buttons_on_right(":minimize,maximize"));
        assert!(!buttons_on_right("minimize,maximize:"));
    }
}
