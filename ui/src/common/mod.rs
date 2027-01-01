//! Constants, widgets and settings handling shared by the windows.

mod controls;
mod dropdown;
mod format;
mod layout;
mod popup;
mod profile;
mod scrollbar;
mod settings;
mod tasks;
mod text_field;
mod theme;
mod tooltip;
mod window;

pub(crate) use controls::{
    Dim, alert, button, checkbox, confirm, footer_button, link, radio, text_box, toggle,
    unported_button,
};
pub(crate) use dropdown::{Dropdown, Picked};
pub(crate) use format::{duration, readable};
pub(crate) use layout::{
    Heights, area, body, group, labelled, navigation, row, scroll_body, tallest,
};
pub(crate) use profile::{ProfileBox, ProfileEvent};
pub(crate) use scrollbar::Scrollbar;
pub(crate) use settings::Settings;
pub(crate) use tasks::{every, launch};
pub(crate) use text_field::TextField;
pub(crate) use theme::{CONTROL_HEIGHT, PROJECT_URL, REPOSITORY_URL, TITLE_SIZE, WINDOW_PADDING_X};
pub(crate) use tooltip::{Tip, hide_tooltip};
pub(crate) use window::{open_dialog, page, window_options};
