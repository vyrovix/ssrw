//! Windows opened beside an element, used by dropdowns and tooltips.

use gpui::popup::{PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupOptions};
use gpui::{
    App, Bounds, Entity, Pixels, SharedString, Size, Task, Window, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, point, prelude::*, px, size,
};

use super::theme::TEXT_SIZE;

/// Opens a window below `anchor`, which is in the coordinates of `window`. It
/// may reach past the edges of that window, but stays on the screen. The second
/// value is set where we had to place it ourselves (X11).
///
/// The window opens after the current update, so the caller has to await the
/// result, and close the window if it is no longer wanted by then.
pub(super) fn open_popup<V: Render>(
    view: Entity<V>,
    anchor: Bounds<Pixels>,
    wanted: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Task<Option<(WindowHandle<V>, bool)>> {
    let display = window.display(cx);
    let display_id = display.as_ref().map(|display| display.id());
    let options = move |kind, bounds| WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        kind,
        is_movable: false,
        is_resizable: false,
        display_id,
        ..Default::default()
    };

    // Wayland: the compositor places the popup against its parent.
    let popup = PopupOptions {
        parent: window.window_handle(),
        anchor_rect: anchor,
        anchor: PopupAnchor::BottomLeft,
        gravity: PopupGravity::BottomRight,
        constraint_adjustment: PopupConstraintAdjustment::SLIDE_X
            | PopupConstraintAdjustment::FLIP_Y
            | PopupConstraintAdjustment::RESIZE_Y,
        offset: Default::default(),
        grab: false,
    };
    let native = view.clone();
    let bounds = Bounds::new(anchor.origin, wanted);
    let screen = display.map(|display| display.bounds());
    let parent = window.bounds().origin;

    cx.spawn(async move |cx| {
        if let Ok(handle) = cx
            .open_window(
                options(WindowKind::AnchoredPopup(popup), bounds),
                move |_, _| native,
            )
            .await
        {
            return Some((handle, false));
        }

        // Elsewhere we give the position on the screen.
        let screen = screen?;
        let [screen_x, screen_y, screen_width, screen_height] = [
            screen.origin.x,
            screen.origin.y,
            screen.size.width,
            screen.size.height,
        ]
        .map(f32::from);
        let x = f32::from(parent.x) + f32::from(anchor.origin.x);
        let top = f32::from(parent.y) + f32::from(anchor.origin.y);
        let bottom = top + f32::from(anchor.size.height);
        let below = screen_y + screen_height - bottom;
        let above = top - screen_y;
        let width = f32::from(wanted.width).min(screen_width);
        let height = f32::from(wanted.height);
        let (y, height) = if height <= below || below >= above {
            (bottom, height.min(below))
        } else {
            (top - height.min(above), height.min(above))
        };
        let x = x.min(screen_x + screen_width - width).max(screen_x);
        let bounds = Bounds::new(point(px(x), px(y)), size(px(width), px(height.max(1.))));
        cx.open_window(options(WindowKind::PopUp, bounds), move |_, _| view)
            .await
            .ok()
            .map(|handle| (handle, true))
    })
}

/// The width of one line of text in the interface's font.
pub(super) fn text_width(text: &str, window: &Window) -> f32 {
    let run = window.text_style().to_run(text.len());
    let line = window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(TEXT_SIZE),
        &[run],
        None,
    );
    f32::from(line.x_for_index(text.len()))
}
