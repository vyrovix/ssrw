//! What GPUI cannot do: choosing an area of the screen and drawing marks on it.
//! Everything here is in physical pixels, as the recorder expects.

use std::error::Error;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt, CreateGCAux, CreateWindowAux, EventMask, GrabMode, GrabStatus,
    Rectangle, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;

/// Left, top, width and height.
pub(crate) type Area = [u32; 4];

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

const COLOR: u32 = 0xe01b24;
const THICKNESS: i32 = 3;
const ESCAPE: u8 = 9;

/// Windows drawn over the screen. They go away when this is dropped, as that
/// closes their connection.
pub(crate) struct Marks {
    connection: RustConnection,
    root: Window,
    depth: u8,
}

impl Marks {
    fn new() -> Result<Self> {
        let (connection, screen) = x11rb::connect(None)?;
        let screen = &connection.setup().roots[screen];
        let (root, depth) = (screen.root, screen.root_depth);
        Ok(Marks {
            connection,
            root,
            depth,
        })
    }

    fn window(&self, [x, y, width, height]: [i32; 4], aux: CreateWindowAux) -> Result<Window> {
        let window = self.connection.generate_id()?;
        self.connection.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            self.root,
            x as i16,
            y as i16,
            width.max(1) as u16,
            height.max(1) as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &aux.override_redirect(1),
        )?;
        Ok(window)
    }

    /// Four strips just outside the area, so that they are not recorded.
    fn outline(&self, area: Area) -> Result<Vec<Window>> {
        let [x, y, width, height] = area.map(|value| value as i32);
        let t = THICKNESS;
        let mut windows = Vec::new();
        for strip in [
            [x - t, y - t, width + 2 * t, t],
            [x - t, y + height, width + 2 * t, t],
            [x - t, y, t, height],
            [x + width, y, t, height],
        ] {
            let window = self.window(strip, CreateWindowAux::new().background_pixel(COLOR))?;
            self.connection.map_window(window)?;
            windows.push(window);
        }
        self.connection.flush()?;
        Ok(windows)
    }

    /// A box with a line of text in the corner of each area.
    fn label(&self, [x, y, ..]: Area, text: &str) -> Result<()> {
        let connection = &self.connection;
        let (width, height) = (140, 40);
        let pixmap = connection.generate_id()?;
        connection.create_pixmap(self.depth, pixmap, self.root, width, height)?;
        let font = connection.generate_id()?;
        connection.open_font(font, b"fixed")?;
        let background = connection.generate_id()?;
        connection.create_gc(background, pixmap, &CreateGCAux::new().foreground(0))?;
        let whole = Rectangle {
            x: 0,
            y: 0,
            width,
            height,
        };
        connection.poly_fill_rectangle(pixmap, background, &[whole])?;
        let ink = connection.generate_id()?;
        let aux = CreateGCAux::new().foreground(0xffffff).background(0).font(font);
        connection.create_gc(ink, pixmap, &aux)?;
        connection.image_text8(pixmap, ink, 40, 24, text.as_bytes())?;
        let bounds = [x as i32, y as i32, width.into(), height.into()];
        let window = self.window(bounds, CreateWindowAux::new().background_pixmap(pixmap))?;
        connection.map_window(window)?;
        connection.flush()?;
        Ok(())
    }
}

/// Marks an area until the result is dropped.
pub(crate) fn outline(area: Area) -> Option<Marks> {
    let marks = Marks::new().and_then(|marks| marks.outline(area).map(|_| marks));
    marks.map_err(|error| eprintln!("Can't mark the area: {error}")).ok()
}

/// Numbers the screens until the result is dropped.
pub(crate) fn number_screens(screens: &[Area]) -> Option<Marks> {
    let marks = Marks::new().and_then(|marks| {
        for (i, screen) in screens.iter().enumerate() {
            marks.label(*screen, &format!("Screen {}", i + 1))?;
        }
        Ok(marks)
    });
    marks.map_err(|error| eprintln!("Can't label the screens: {error}")).ok()
}

/// The rectangle between two corners.
fn between(a: (i16, i16), b: (i16, i16)) -> Area {
    [
        a.0.min(b.0).max(0) as u32,
        a.1.min(b.1).max(0) as u32,
        a.0.abs_diff(b.0).into(),
        a.1.abs_diff(b.1).into(),
    ]
}

/// The window at a point: without its decorations if the point is inside that
/// part, and with them otherwise.
fn window_at(marks: &Marks, x: i16, y: i16) -> Result<Option<Area>> {
    let c = &marks.connection;
    let top = c.translate_coordinates(marks.root, marks.root, x, y)?.reply()?.child;
    if top == x11rb::NONE {
        return Ok(None);
    }
    let outer = c.get_geometry(top)?.reply()?;
    let border = 2 * u32::from(outer.border_width);
    let outer = [
        outer.x.max(0) as u32,
        outer.y.max(0) as u32,
        u32::from(outer.width) + border,
        u32::from(outer.height) + border,
    ];
    // The program's own window is the one the window manager gave a state.
    let state = c.intern_atom(false, b"WM_STATE")?.reply()?.atom;
    let mut search = vec![top];
    while let Some(window) = search.pop() {
        let property = c.get_property(false, window, state, AtomEnum::ANY, 0, 1)?.reply()?;
        if property.type_ != x11rb::NONE {
            let geometry = c.get_geometry(window)?.reply()?;
            let origin = c.translate_coordinates(window, marks.root, 0, 0)?.reply()?;
            let inner = [
                origin.dst_x.max(0) as u32,
                origin.dst_y.max(0) as u32,
                geometry.width.into(),
                geometry.height.into(),
            ];
            let (px, py) = (x.max(0) as u32, y.max(0) as u32);
            let inside = px >= inner[0]
                && px < inner[0] + inner[2]
                && py >= inner[1]
                && py < inner[1] + inner[3];
            return Ok(Some(if inside { inner } else { outer }));
        }
        search.extend(c.query_tree(window)?.reply()?.children);
    }
    Ok(Some(outer))
}

/// Lets the user drag a rectangle, or click a window. Blocks until then.
/// Escape or another mouse button gives up.
pub(crate) fn select(window: bool) -> Result<Option<Area>> {
    let marks = Marks::new()?;
    let c = &marks.connection;
    let font = c.generate_id()?;
    c.open_font(font, b"cursor")?;
    let cursor = c.generate_id()?;
    // The crosshair of the standard cursor font.
    c.create_glyph_cursor(cursor, font, font, 34, 35, 0, 0, 0, 0xffff, 0xffff, 0xffff)?;
    let grabbed = c
        .grab_pointer(
            false,
            marks.root,
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            cursor,
            x11rb::CURRENT_TIME,
        )?
        .reply()?;
    if grabbed.status != GrabStatus::SUCCESS {
        return Err("the pointer is in use by another program".into());
    }
    c.grab_keyboard(
        false,
        marks.root,
        x11rb::CURRENT_TIME,
        GrabMode::ASYNC,
        GrabMode::ASYNC,
    )?
    .reply()?;

    let mut start = None;
    let mut drawn: Vec<Window> = Vec::new();
    loop {
        match c.wait_for_event()? {
            Event::ButtonPress(event) if event.detail == 1 => {
                start = Some((event.root_x, event.root_y));
            }
            Event::ButtonPress(_) => return Ok(None),
            Event::KeyPress(event) if event.detail == ESCAPE => return Ok(None),
            Event::MotionNotify(event) if !window => {
                if let Some(start) = start {
                    for old in drawn.drain(..) {
                        c.destroy_window(old)?;
                    }
                    drawn = marks.outline(between(start, (event.root_x, event.root_y)))?;
                }
            }
            Event::ButtonRelease(event) if event.detail == 1 && start.is_some() => {
                // So that the marks are not taken for the window.
                for old in drawn.drain(..) {
                    c.destroy_window(old)?;
                }
                let end = (event.root_x, event.root_y);
                return match start {
                    _ if window => window_at(&marks, end.0, end.1),
                    Some(start) => {
                        let area = between(start, end);
                        Ok((area[2] > 0 && area[3] > 0).then_some(area))
                    }
                    None => Ok(None),
                };
            }
            _ => {}
        }
    }
}
