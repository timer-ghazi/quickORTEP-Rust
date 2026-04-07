use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

use crate::render::canvas::Canvas;
use crate::render::color::Color;

/// X11 backend with double-buffered pixmap rendering.
pub struct X11Backend {
    conn: x11rb::rust_connection::RustConnection,
    _screen_num: usize,
    window: Window,
    pixmap: Pixmap,
    gc: Gcontext,
    width: u32,
    height: u32,
    _depth: u8,
    font: Font,
    font_width: f64,
    font_height: f64,
    wm_delete_window: Atom,
}

impl X11Backend {
    /// Open a new X11 window.
    pub fn new(width: u32, height: u32, title: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let (conn, screen_num) = x11rb::connect(None)?;
        let screen = &conn.setup().roots[screen_num];
        let depth = screen.root_depth;

        let window = conn.generate_id()?;
        conn.create_window(
            depth,
            window,
            screen.root,
            0, 0,
            width.try_into().unwrap_or(700),
            height.try_into().unwrap_or(700),
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new()
                .background_pixel(screen.black_pixel)
                .event_mask(
                    EventMask::EXPOSURE
                        | EventMask::KEY_PRESS
                        | EventMask::BUTTON_PRESS
                        | EventMask::BUTTON_RELEASE
                        | EventMask::POINTER_MOTION
                        | EventMask::STRUCTURE_NOTIFY,
                ),
        )?;

        conn.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            title.as_bytes(),
        )?;

        let pixmap = conn.generate_id()?;
        conn.create_pixmap(depth, pixmap, window, width.try_into().unwrap_or(700), height.try_into().unwrap_or(700))?;

        let gc = conn.generate_id()?;
        conn.create_gc(gc, pixmap, &CreateGCAux::new())?;

        let font = conn.generate_id()?;
        conn.open_font(font, b"fixed")?;

        let font_info = conn.query_font(font)?.reply()?;
        let font_width = font_info.max_bounds.character_width as f64;
        let font_height = (font_info.font_ascent + font_info.font_descent) as f64;

        conn.change_gc(gc, &ChangeGCAux::new().font(font))?;

        // Register WM_DELETE_WINDOW so closing the window sends a ClientMessage
        // instead of killing the connection.
        let wm_protocols = conn.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
        let wm_delete_window = conn.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            wm_protocols,
            AtomEnum::ATOM,
            &[wm_delete_window],
        )?;

        conn.map_window(window)?;
        conn.flush()?;

        Ok(Self {
            conn, _screen_num: screen_num, window, pixmap, gc,
            width, height, _depth: depth, font, font_width, font_height,
            wm_delete_window,
        })
    }

    fn set_color(&self, color: Color) {
        let _ = self.conn.change_gc(self.gc, &ChangeGCAux::new().foreground(color.to_pixel()));
    }

    fn set_line_width(&self, width: u32) {
        let _ = self.conn.change_gc(self.gc, &ChangeGCAux::new().line_width(width));
    }

    pub fn set_title(&self, title: &str) {
        let _ = self.conn.change_property8(
            PropMode::REPLACE, self.window, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes(),
        );
    }

    pub fn wait_event(&self) -> Result<Event, x11rb::errors::ConnectionError> {
        self.conn.wait_for_event()
    }

    pub fn poll_event(&self) -> Result<Option<Event>, x11rb::errors::ConnectionError> {
        self.conn.poll_for_event()
    }

    /// Returns true if the event is a WM_DELETE_WINDOW client message (window close).
    pub fn is_close_event(&self, event: &Event) -> bool {
        if let Event::ClientMessage(msg) = event {
            msg.data.as_data32()[0] == self.wm_delete_window
        } else {
            false
        }
    }

    /// Look up a keysym from a keycode using the X11 keyboard mapping.
    /// When `shift` is true, returns the shifted keysym (index 1) if available.
    pub fn keycode_to_keysym(&self, keycode: u8, shift: bool) -> u32 {
        let reply = self.conn.get_keyboard_mapping(keycode, 1);
        match reply {
            Ok(cookie) => match cookie.reply() {
                Ok(mapping) => {
                    let idx = if shift { 1 } else { 0 };
                    if let Some(&keysym) = mapping.keysyms.get(idx) {
                        if keysym != 0 {
                            keysym
                        } else {
                            // Fallback to unshifted if shifted keysym is 0
                            mapping.keysyms.first().copied().unwrap_or(0)
                        }
                    } else {
                        mapping.keysyms.first().copied().unwrap_or(0)
                    }
                }
                Err(_) => 0,
            },
            Err(_) => 0,
        }
    }
}

impl Canvas for X11Backend {
    fn draw_filled_circle(&mut self, cx: f64, cy: f64, radius: f64, color: Color) {
        if (radius as i16) < 1 { return; }
        self.set_color(color);
        let x = (cx - radius) as i16;
        let y = (cy - radius) as i16;
        let d = (radius * 2.0) as u16;
        let _ = self.conn.poly_fill_arc(self.pixmap, self.gc, &[Arc {
            x, y, width: d, height: d, angle1: 0, angle2: 360 * 64,
        }]);
    }

    fn draw_circle_border(&mut self, cx: f64, cy: f64, radius: f64, color: Color, thickness: f64) {
        if (radius as i16) < 1 { return; }
        self.set_color(color);
        self.set_line_width(thickness.round().max(1.0) as u32);
        let x = (cx - radius) as i16;
        let y = (cy - radius) as i16;
        let d = (radius * 2.0) as u16;
        let _ = self.conn.poly_arc(self.pixmap, self.gc, &[Arc {
            x, y, width: d, height: d, angle1: 0, angle2: 360 * 64,
        }]);
    }

    fn draw_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, thickness: f64, color: Color) {
        self.set_color(color);
        self.set_line_width(thickness.round().max(1.0) as u32);
        let _ = self.conn.poly_segment(self.pixmap, self.gc, &[Segment {
            x1: x1 as i16, y1: y1 as i16, x2: x2 as i16, y2: y2 as i16,
        }]);
    }

    fn draw_dashed_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64,
                         thickness: f64, color: Color, dash_on: f64, dash_off: f64) {
        self.set_color(color);
        self.set_line_width(thickness.round().max(1.0) as u32);
        let values = ChangeGCAux::new().line_style(LineStyle::ON_OFF_DASH);
        let _ = self.conn.change_gc(self.gc, &values);
        let _ = self.conn.set_dashes(self.gc, 0, &[
            dash_on.round().max(1.0) as u8,
            dash_off.round().max(1.0) as u8,
        ]);
        let _ = self.conn.poly_segment(self.pixmap, self.gc, &[Segment {
            x1: x1 as i16, y1: y1 as i16, x2: x2 as i16, y2: y2 as i16,
        }]);
        // Reset to solid
        let solid = ChangeGCAux::new().line_style(LineStyle::SOLID);
        let _ = self.conn.change_gc(self.gc, &solid);
    }

    fn draw_arc(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, angle_start: f64, angle_end: f64, thickness: f64, color: Color) {
        self.set_color(color);
        self.set_line_width(thickness.round().max(1.0) as u32);
        let x = (cx - rx) as i16;
        let y = (cy - ry) as i16;
        let w = (rx * 2.0) as u16;
        let h = (ry * 2.0) as u16;
        let start = (angle_start * 64.0) as i16;
        let extent = ((angle_end - angle_start) * 64.0) as i16;
        let _ = self.conn.poly_arc(self.pixmap, self.gc, &[Arc {
            x, y, width: w, height: h, angle1: start, angle2: extent,
        }]);
    }

    fn draw_filled_triangle(&mut self, points: [(f64, f64); 3], color: Color) {
        self.set_color(color);
        let pts: Vec<Point> = points.iter().map(|&(x, y)| Point { x: x as i16, y: y as i16 }).collect();
        let _ = self.conn.fill_poly(self.pixmap, self.gc, PolyShape::CONVEX, CoordMode::ORIGIN, &pts);
    }

    fn draw_text(&mut self, x: f64, y: f64, text: &str, color: Color, _font_size: f64) {
        if text.is_empty() { return; }
        self.set_color(color);
        let _ = self.conn.image_text8(self.pixmap, self.gc, x as i16, y as i16, text.as_bytes());
    }

    fn draw_filled_rect(&mut self, x: f64, y: f64, width: f64, height: f64, color: Color) {
        self.set_color(color);
        let _ = self.conn.poly_fill_rectangle(self.pixmap, self.gc, &[Rectangle {
            x: x as i16, y: y as i16, width: width as u16, height: height as u16,
        }]);
    }

    fn get_text_dimensions(&self, text: &str, _font_size: f64) -> (f64, f64) {
        let width = text.len() as f64 * self.font_width;
        (width, self.font_height)
    }

    fn clear(&mut self, color: Color) {
        self.set_color(color);
        let _ = self.conn.poly_fill_rectangle(self.pixmap, self.gc, &[Rectangle {
            x: 0, y: 0, width: self.width as u16, height: self.height as u16,
        }]);
    }

    fn flush(&mut self) {
        let _ = self.conn.copy_area(
            self.pixmap, self.window, self.gc, 0, 0, 0, 0, self.width as u16, self.height as u16,
        );
        let _ = self.conn.flush();
    }

    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

impl Drop for X11Backend {
    fn drop(&mut self) {
        let _ = self.conn.free_pixmap(self.pixmap);
        let _ = self.conn.close_font(self.font);
        let _ = self.conn.destroy_window(self.window);
    }
}
