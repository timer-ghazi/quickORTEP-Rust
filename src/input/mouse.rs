use std::time::Instant;

use crate::command::{Axis, Command};
use crate::ui::selection::SelectMode;


#[derive(Debug)]
pub struct MouseState {
    pub dragging: bool,
    pub press_x: i16,
    pub press_y: i16,
    pub last_x: i16,
    pub last_y: i16,
    pub button: u8,
    pub shift: bool,
    pub moved: bool,
    // Double-click tracking
    last_click_time: Option<Instant>,
    last_click_x: i16,
    last_click_y: i16,
}

impl Default for MouseState {
    fn default() -> Self {
        Self {
            dragging: false,
            press_x: 0, press_y: 0,
            last_x: 0, last_y: 0,
            button: 0, shift: false, moved: false,
            last_click_time: None,
            last_click_x: 0, last_click_y: 0,
        }
    }
}

pub fn handle_button_press(
    state: &mut MouseState, x: i16, y: i16, button: u8, shift: bool,
    zoom_factor: f64,
) -> Option<Command> {
    match button {
        4 => return Some(Command::Zoom { factor: zoom_factor }),
        5 => return Some(Command::Zoom { factor: 1.0 / zoom_factor }),
        _ => {}
    }
    state.dragging = true;
    state.press_x = x;
    state.press_y = y;
    state.last_x = x;
    state.last_y = y;
    state.button = button;
    state.shift = shift;
    state.moved = false;
    None
}

pub fn handle_button_release(state: &mut MouseState) -> Option<Command> {
    let was_dragging = state.dragging;
    state.dragging = false;

    if was_dragging && state.button == 1 && !state.moved {
        let now = Instant::now();
        let is_double_click = if let Some(last_time) = state.last_click_time {
            let elapsed = now.duration_since(last_time);
            let dx = (state.press_x - state.last_click_x).abs();
            let dy = (state.press_y - state.last_click_y).abs();
            elapsed.as_millis() < 400 && dx < 5 && dy < 5
        } else {
            false
        };

        if is_double_click && state.shift {
            // Shift+double-click: reset view
            state.last_click_time = None;
            return Some(Command::ResetView);
        }

        // Record this click for future double-click detection
        state.last_click_time = Some(now);
        state.last_click_x = state.press_x;
        state.last_click_y = state.press_y;

        let mode = if state.shift { SelectMode::Toggle } else { SelectMode::Replace };
        return Some(Command::Select {
            x: state.press_x as f64,
            y: state.press_y as f64,
            mode,
        });
    }
    None
}

pub fn handle_motion(
    state: &mut MouseState, x: i16, y: i16,
    rotation_sensitivity: f64,
) -> Option<Command> {
    const CLICK_THRESHOLD: f64 = 3.0;

    if !state.dragging {
        return None;
    }

    let dx = (x - state.last_x) as f64;
    let dy = (y - state.last_y) as f64;
    state.last_x = x;
    state.last_y = y;

    let total_dx = (x - state.press_x) as f64;
    let total_dy = (y - state.press_y) as f64;
    if (total_dx.powi(2) + total_dy.powi(2)).sqrt() > CLICK_THRESHOLD {
        state.moved = true;
    }

    if !state.moved {
        return None;
    }

    if dx.abs() < 0.5 && dy.abs() < 0.5 {
        return None;
    }

    match state.button {
        1 if state.shift => Some(Command::Rotate { axis: Axis::Z, degrees: dx * rotation_sensitivity }),
        1 => {
            if dx.abs() > dy.abs() {
                Some(Command::Rotate { axis: Axis::Y, degrees: dx * rotation_sensitivity })
            } else {
                Some(Command::Rotate { axis: Axis::X, degrees: dy * rotation_sensitivity })
            }
        }
        2 => Some(Command::Rotate { axis: Axis::Z, degrees: dx * rotation_sensitivity }),
        3 => Some(Command::Pan { dx, dy }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scroll_zoom_in() {
        let mut s = MouseState::default();
        assert!(matches!(handle_button_press(&mut s, 0, 0, 4, false, 1.1), Some(Command::Zoom { factor }) if factor > 1.0));
    }

    #[test]
    fn test_scroll_zoom_out() {
        let mut s = MouseState::default();
        assert!(matches!(handle_button_press(&mut s, 0, 0, 5, false, 1.1), Some(Command::Zoom { factor }) if factor < 1.0));
    }

    #[test]
    fn test_left_drag_rotate() {
        let mut s = MouseState::default();
        handle_button_press(&mut s, 100, 100, 1, false, 1.1);
        handle_motion(&mut s, 120, 100, 0.5); // trigger moved
        let cmd = handle_motion(&mut s, 140, 100, 0.5);
        assert!(matches!(cmd, Some(Command::Rotate { axis: Axis::Y, .. })));
    }

    #[test]
    fn test_right_drag_pan() {
        let mut s = MouseState::default();
        handle_button_press(&mut s, 100, 100, 3, false, 1.1);
        handle_motion(&mut s, 115, 100, 0.5); // trigger moved
        let cmd = handle_motion(&mut s, 125, 105, 0.5);
        assert!(matches!(cmd, Some(Command::Pan { .. })));
    }

    #[test]
    fn test_click_produces_select() {
        let mut s = MouseState::default();
        handle_button_press(&mut s, 100, 100, 1, false, 1.1);
        let cmd = handle_button_release(&mut s);
        assert!(matches!(cmd, Some(Command::Select { x, y, mode }) if x == 100.0 && y == 100.0 && mode == SelectMode::Replace));
    }

    #[test]
    fn test_shift_click_toggle_select() {
        let mut s = MouseState::default();
        handle_button_press(&mut s, 50, 50, 1, true, 1.1);
        let cmd = handle_button_release(&mut s);
        assert!(matches!(cmd, Some(Command::Select { mode: SelectMode::Toggle, .. })));
    }

    #[test]
    fn test_drag_no_select() {
        let mut s = MouseState::default();
        handle_button_press(&mut s, 100, 100, 1, false, 1.1);
        handle_motion(&mut s, 120, 120, 0.5);
        let cmd = handle_button_release(&mut s);
        assert!(cmd.is_none());
    }

    #[test]
    fn test_no_motion_without_drag() {
        let mut s = MouseState::default();
        assert!(handle_motion(&mut s, 100, 100, 0.5).is_none());
    }

    #[test]
    fn test_shift_double_click_reset() {
        let mut s = MouseState::default();
        // First click
        handle_button_press(&mut s, 100, 100, 1, true, 1.1);
        let cmd1 = handle_button_release(&mut s);
        assert!(matches!(cmd1, Some(Command::Select { .. })));
        // Second click at same position, within double-click time
        handle_button_press(&mut s, 100, 100, 1, true, 1.1);
        let cmd2 = handle_button_release(&mut s);
        assert!(matches!(cmd2, Some(Command::ResetView)));
    }
}
