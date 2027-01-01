//! A combo box.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, ClickEvent, Context, EventEmitter, Pixels, SharedString, WeakEntity, Window,
    WindowHandle, canvas, div, prelude::*, px, relative, rgb, size,
};

use super::controls::Dim;
use super::popup::{open_popup, text_width};
use super::theme::{
    BORDER, BUTTON_HOVER, CONTROL_BACKGROUND, CONTROL_HEIGHT, CONTROL_OVERHANG, LINE_HEIGHT,
    TEXT_COLOR, TEXT_SIZE,
};
use super::tooltip::Tip;

/// Sent when the user picks an item of a [`Dropdown`].
pub(crate) struct Picked;

const ITEM_HEIGHT: f32 = 24.;
const LIST_HEIGHT: f32 = 240.;

/// The window below an open [`Dropdown`].
struct DropdownList {
    items: Vec<SharedString>,
    owner: WeakEntity<Dropdown>,
}

impl Render for DropdownList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.items.iter().enumerate().map(|(index, item)| {
            div()
                .id(("item", index))
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(ITEM_HEIGHT))
                .px_2()
                .whitespace_nowrap()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(BUTTON_HOVER)))
                .child(item.clone())
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.owner
                        .update(cx, |owner, cx| owner.pick(index, cx))
                        .ok();
                    window.remove_window();
                }))
        });
        div()
            .id("list")
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(CONTROL_BACKGROUND))
            .text_color(rgb(TEXT_COLOR))
            .text_size(px(TEXT_SIZE))
            .line_height(relative(LINE_HEIGHT))
            .children(items)
    }
}

/// Where the button and its window were when the list was opened.
type Placement = (Bounds<Pixels>, Bounds<Pixels>);

struct OpenList {
    window: WindowHandle<DropdownList>,
    placement: Placement,
    /// Placed by us, so it never has the keyboard.
    positioned: bool,
}

/// A combo box.
pub(crate) struct Dropdown {
    id: &'static str,
    items: Vec<SharedString>,
    selected: usize,
    open: Option<OpenList>,
    /// The number of the list that is still opening, if one is.
    opening: Option<u64>,
    /// How many lists have been asked for.
    requests: u64,
    /// Where the button was last drawn.
    button: Rc<Cell<Bounds<Pixels>>>,
    enabled: bool,
    tip: Option<&'static str>,
}

impl EventEmitter<Picked> for Dropdown {}

impl Dropdown {
    pub(crate) fn new(id: &'static str, items: Vec<String>, tip: Option<&'static str>) -> Self {
        Dropdown {
            id,
            items: items.into_iter().map(Into::into).collect(),
            selected: 0,
            open: None,
            opening: None,
            requests: 0,
            button: Rc::default(),
            enabled: true,
            tip,
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub(crate) fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index.min(self.items.len().saturating_sub(1));
        cx.notify();
    }

    pub(crate) fn set_items(&mut self, items: Vec<String>, cx: &mut Context<Self>) {
        self.items = items.into_iter().map(Into::into).collect();
        self.select(self.selected, cx);
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.enabled = enabled;
        if !enabled {
            self.close(cx);
        }
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.opening = None;
        if let Some(open) = self.open.take() {
            open.window
                .update(cx, |_, window, _| window.remove_window())
                .ok();
            cx.notify();
        }
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        // The list closes itself.
        self.open = None;
        self.opening = None;
        self.selected = index;
        cx.emit(Picked);
        cx.notify();
    }

    /// Opens the list below the button, or closes it.
    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() || self.opening.is_some() {
            self.close(cx);
            return;
        }
        if !self.enabled || self.items.is_empty() {
            return;
        }
        let anchor = self.button.get();
        let width = self
            .items
            .iter()
            .map(|item| text_width(item, window) + 24.)
            .fold(f32::from(anchor.size.width), f32::max);
        let height = (self.items.len() as f32 * ITEM_HEIGHT + 2.).min(LIST_HEIGHT);
        let list = DropdownList {
            items: self.items.clone(),
            owner: cx.weak_entity(),
        };
        let view = cx.new(|_| list);
        let wanted = size(px(width), px(height));
        let opening = open_popup(view, anchor, wanted, window, cx);
        let placement = (anchor, window.bounds());
        self.requests += 1;
        let request = self.requests;
        self.opening = Some(request);
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            let unwanted = this.update(cx, |this, cx| {
                if this.opening != Some(request) {
                    return opened.map(|(handle, _)| handle);
                }
                this.opening = None;
                this.open = opened.map(|(handle, positioned)| OpenList {
                    window: handle,
                    placement,
                    positioned,
                });
                cx.notify();
                None
            });
            // Closed while the window was still opening.
            if let Ok(Some(handle)) = unwanted {
                handle
                    .update(cx, |_, window, _| window.remove_window())
                    .ok();
            }
        })
        .detach();
        cx.notify();
    }
}

impl Render for Dropdown {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.items.get(self.selected).cloned().unwrap_or_default();
        let enabled = self.enabled;
        let button = self.button.clone();
        let open = self
            .open
            .as_ref()
            .map(|open| (open.placement, open.positioned));
        let owner = cx.weak_entity();
        // Records where the button is, and closes the list if it moves away.
        let tracker = canvas(
            move |bounds, window, cx| {
                button.set(bounds);
                let Some((placement, positioned)) = open else {
                    return;
                };
                let moved = placement != (bounds, window.bounds());
                if moved || (positioned && !window.is_window_active()) {
                    window.defer(cx, move |_, cx| {
                        owner.update(cx, |this, cx| this.close(cx)).ok();
                    });
                }
            },
            |_, _, _, _| (),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .id(self.id)
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .h(px(CONTROL_HEIGHT + 2. * CONTROL_OVERHANG))
            .my(px(-CONTROL_OVERHANG))
            .px_2()
            .border_1()
            .border_color(rgb(BORDER))
            .rounded(px(3.))
            .bg(rgb(CONTROL_BACKGROUND))
            .child(div().flex_1().min_w_0().truncate().child(current))
            .child("▾")
            .child(tracker)
            .dimmed(!enabled)
            .when_some(self.tip, |el, tip| el.tip(tip))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle(window, cx)))
            // A click anywhere else in this window closes the list.
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close(cx)))
    }
}
