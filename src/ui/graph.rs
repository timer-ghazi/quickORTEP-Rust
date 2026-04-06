use crate::render::canvas::Canvas;
use crate::render::config::RenderConfig;

// ---------------------------------------------------------------------------
// Graph data-mode (what quantity is plotted)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GraphMode {
    Off,
    Energy,
    BondLength,
    Angle,
    Dihedral,
}

pub struct GraphState {
    pub mode: GraphMode,
    pub display: GraphDisplayMode,
}

impl Default for GraphState {
    fn default() -> Self {
        Self {
            mode: GraphMode::Off,
            display: GraphDisplayMode::Minimal,
        }
    }
}

// ---------------------------------------------------------------------------
// Graph display mode (thumbnail vs full-size)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GraphDisplayMode {
    Minimal, // 150x80 thumbnail in bottom-right
    Full,    // 500x300 centered
}

// ---------------------------------------------------------------------------
// GraphViewer — stateless value built each render frame
// ---------------------------------------------------------------------------

pub struct GraphViewer<'a> {
    // Data
    pub data: &'a [Option<f64>],
    pub current_frame: usize,

    // Titles
    pub title: &'a str,
    pub x_axis_label: &'a str, // e.g. "Frame"
    pub y_axis_label: &'a str, // e.g. "kcal/mol", "Å", "deg"

    // Layout
    pub display: GraphDisplayMode,
}

impl<'a> GraphViewer<'a> {
    /// Draw the graph onto `canvas` using colours/dimensions from `config`.
    pub fn draw(&self, canvas: &mut dyn Canvas, config: &RenderConfig) {
        if self.data.is_empty() {
            return;
        }

        // Collect valid (index, value) pairs
        let valid: Vec<(usize, f64)> = self
            .data
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.map(|val| (i, val)))
            .collect();

        // Compute region
        let (gx, gy, gw, gh) = self.compute_region(canvas, config);

        // Margins (inside the region)
        let (ml, mr, mt, mb) = self.margins();

        // Plot area
        let plot_x = gx + ml;
        let plot_y = gy + mt;
        let plot_w = (gw - ml - mr).max(1.0);
        let plot_h = (gh - mt - mb).max(1.0);

        let axis_color = config.graph_axis_color;
        let data_color = config.graph_data_color;
        let indicator_color = config.graph_indicator_color;
        let axis_thickness = 2.0;
        let data_thickness = 2.0;
        let tick_thickness = 2.0;

        // Black background for Full mode (X11 has no alpha blending)
        if self.display == GraphDisplayMode::Full {
            let pad = 10.0;
            canvas.draw_filled_rect(
                gx - pad, gy - pad, gw + 2.0 * pad, gh + 2.0 * pad,
                crate::render::color::Color::new(0, 0, 0),
            );
        }

        // "No data" message
        if valid.is_empty() {
            canvas.draw_text(
                plot_x + 10.0,
                plot_y + plot_h / 2.0,
                "No data",
                axis_color,
                12.0,
            );
            return;
        }

        // Value range
        let min_v = valid.iter().map(|(_, v)| *v).fold(f64::INFINITY, f64::min);
        let max_v = valid
            .iter()
            .map(|(_, v)| *v)
            .fold(f64::NEG_INFINITY, f64::max);
        let v_range = (max_v - min_v).max(1e-10);
        let n_frames = self.data.len();

        // Coordinate mapping closures
        let frame_to_x = |f: usize| -> f64 {
            if n_frames <= 1 {
                plot_x + plot_w / 2.0
            } else {
                plot_x + (f as f64 / (n_frames - 1) as f64) * plot_w
            }
        };
        let val_to_y = |v: f64| -> f64 {
            plot_y + plot_h - ((v - min_v) / v_range) * plot_h
        };

        // --- Axes (L-shape) ---
        canvas.draw_line(
            plot_x, plot_y, plot_x, plot_y + plot_h, axis_thickness, axis_color,
        );
        canvas.draw_line(
            plot_x,
            plot_y + plot_h,
            plot_x + plot_w,
            plot_y + plot_h,
            axis_thickness,
            axis_color,
        );

        // --- Tick marks ---
        let (major_count, draw_labels, minor_per_major) = match self.display {
            GraphDisplayMode::Minimal => (4usize, false, 0usize),
            GraphDisplayMode::Full => (5, true, 4),
        };
        let tick_len = 5.0;
        let minor_tick_len = tick_len * 0.5;

        // X-axis ticks
        self.draw_ticks_x(
            canvas,
            plot_x,
            plot_y + plot_h,
            plot_w,
            n_frames,
            major_count,
            minor_per_major,
            tick_len,
            minor_tick_len,
            tick_thickness,
            draw_labels,
            axis_color,
        );

        // Y-axis ticks
        self.draw_ticks_y(
            canvas,
            plot_x,
            plot_y,
            plot_h,
            min_v,
            max_v,
            major_count,
            minor_per_major,
            tick_len,
            minor_tick_len,
            tick_thickness,
            draw_labels,
            axis_color,
        );

        // --- Data line ---
        for i in 1..valid.len() {
            let (f1, v1) = valid[i - 1];
            let (f2, v2) = valid[i];
            canvas.draw_line(
                frame_to_x(f1),
                val_to_y(v1),
                frame_to_x(f2),
                val_to_y(v2),
                data_thickness,
                data_color,
            );
        }

        // --- Current-frame indicator ---
        let indicator_r = match self.display {
            GraphDisplayMode::Minimal => 4.0,
            GraphDisplayMode::Full => 8.0,
        };
        if let Some(current_val) = self.data.get(self.current_frame).copied().flatten() {
            let ix = frame_to_x(self.current_frame);
            let iy = val_to_y(current_val);
            canvas.draw_filled_circle(ix, iy, indicator_r, indicator_color);
        }

        // --- Title ---
        let font_size = match self.display {
            GraphDisplayMode::Minimal => 10.0,
            GraphDisplayMode::Full => 12.0,
        };
        if !self.title.is_empty() {
            match self.display {
                GraphDisplayMode::Minimal => {
                    // Right-aligned above graph region
                    let (tw, _) = canvas.get_text_dimensions(self.title, font_size);
                    canvas.draw_text(
                        gx + gw - tw,
                        gy - 3.0,
                        self.title,
                        axis_color,
                        font_size,
                    );
                }
                GraphDisplayMode::Full => {
                    // Centered above graph region
                    let (tw, _) = canvas.get_text_dimensions(self.title, font_size);
                    canvas.draw_text(
                        gx + (gw - tw) / 2.0,
                        gy - 5.0,
                        self.title,
                        axis_color,
                        font_size,
                    );
                }
            }
        }

        // --- Axis labels (Full mode only) ---
        if self.display == GraphDisplayMode::Full {
            let label_fs = 11.0;
            // X-axis label: centered below x-axis tick labels
            if !self.x_axis_label.is_empty() {
                let (tw, _) = canvas.get_text_dimensions(self.x_axis_label, label_fs);
                canvas.draw_text(
                    plot_x + (plot_w - tw) / 2.0,
                    plot_y + plot_h + 35.0,
                    self.x_axis_label,
                    axis_color,
                    label_fs,
                );
            }
            // Y-axis label: positioned at the top of the y-axis, left of tick labels
            if !self.y_axis_label.is_empty() {
                let (tw, _) = canvas.get_text_dimensions(self.y_axis_label, label_fs);
                canvas.draw_text(
                    plot_x - tw - 10.0,
                    plot_y - 8.0,
                    self.y_axis_label,
                    axis_color,
                    label_fs,
                );
            }
        }
    }

    // -----------------------------------------------------------------------
    // Private helpers
    // -----------------------------------------------------------------------

    fn compute_region(&self, canvas: &dyn Canvas, config: &RenderConfig) -> (f64, f64, f64, f64) {
        let (cw, ch) = canvas.size();
        match self.display {
            GraphDisplayMode::Minimal => {
                let gw = config.graph_thumb_width;
                let gh = config.graph_thumb_height;
                let m = config.graph_thumb_margin;
                let gx = cw as f64 - gw - m;
                let gy = ch as f64 - gh - m;
                (gx, gy, gw, gh)
            }
            GraphDisplayMode::Full => {
                let gw = config.graph_full_width;
                let gh = config.graph_full_height;
                let gx = (cw as f64 - gw) / 2.0;
                let gy = (ch as f64 - gh) / 2.0;
                (gx, gy, gw, gh)
            }
        }
    }

    fn margins(&self) -> (f64, f64, f64, f64) {
        match self.display {
            GraphDisplayMode::Minimal => (10.0, 10.0, 10.0, 10.0),
            GraphDisplayMode::Full => (50.0, 20.0, 20.0, 40.0),
        }
    }

    fn draw_ticks_x(
        &self,
        canvas: &mut dyn Canvas,
        axis_x: f64,
        axis_y: f64,
        axis_w: f64,
        n_frames: usize,
        major_count: usize,
        minor_per_major: usize,
        tick_len: f64,
        minor_tick_len: f64,
        thickness: f64,
        draw_labels: bool,
        color: crate::render::color::Color,
    ) {
        if major_count < 2 || n_frames < 2 {
            return;
        }
        let x_min = 0.0_f64;
        let x_max = (n_frames - 1) as f64;
        let ticks = compute_ticks(x_min, x_max, major_count);

        for &tick_val in &ticks {
            let frac = (tick_val - x_min) / (x_max - x_min).max(1e-10);
            let tx = axis_x + frac * axis_w;
            canvas.draw_line(tx, axis_y, tx, axis_y + tick_len, thickness, color);

            if draw_labels {
                let label = format!("{}", tick_val.round() as i64);
                let (tw, _) = canvas.get_text_dimensions(&label, 10.0);
                canvas.draw_text(tx - tw / 2.0, axis_y + tick_len + 12.0, &label, color, 10.0);
            }
        }

        // Minor ticks
        if minor_per_major > 0 && ticks.len() >= 2 {
            for i in 0..ticks.len() - 1 {
                let span = ticks[i + 1] - ticks[i];
                for m in 1..=minor_per_major {
                    let minor_val = ticks[i] + span * m as f64 / (minor_per_major + 1) as f64;
                    let frac = (minor_val - x_min) / (x_max - x_min).max(1e-10);
                    let tx = axis_x + frac * axis_w;
                    canvas.draw_line(tx, axis_y, tx, axis_y + minor_tick_len, thickness, color);
                }
            }
        }
    }

    fn draw_ticks_y(
        &self,
        canvas: &mut dyn Canvas,
        axis_x: f64,
        plot_top: f64,
        plot_h: f64,
        min_v: f64,
        max_v: f64,
        major_count: usize,
        minor_per_major: usize,
        tick_len: f64,
        minor_tick_len: f64,
        thickness: f64,
        draw_labels: bool,
        color: crate::render::color::Color,
    ) {
        if major_count < 2 {
            return;
        }
        let v_range = (max_v - min_v).max(1e-10);
        let ticks = compute_ticks(min_v, max_v, major_count);

        for &tick_val in &ticks {
            let frac = (tick_val - min_v) / v_range;
            let ty = plot_top + plot_h - frac * plot_h;
            canvas.draw_line(axis_x - tick_len, ty, axis_x, ty, thickness, color);

            if draw_labels {
                let label = format!("{:.2}", tick_val);
                let (tw, _) = canvas.get_text_dimensions(&label, 10.0);
                canvas.draw_text(axis_x - tick_len - tw - 4.0, ty + 4.0, &label, color, 10.0);
            }
        }

        // Minor ticks
        if minor_per_major > 0 && ticks.len() >= 2 {
            for i in 0..ticks.len() - 1 {
                let span = ticks[i + 1] - ticks[i];
                for m in 1..=minor_per_major {
                    let minor_val = ticks[i] + span * m as f64 / (minor_per_major + 1) as f64;
                    let frac = (minor_val - min_v) / v_range;
                    let ty = plot_top + plot_h - frac * plot_h;
                    canvas.draw_line(
                        axis_x - minor_tick_len,
                        ty,
                        axis_x,
                        ty,
                        thickness,
                        color,
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tick computation helper
// ---------------------------------------------------------------------------

/// Return `count` evenly spaced values spanning `[min, max]`.
fn compute_ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    if count < 2 {
        return vec![min];
    }
    let step = (max - min) / (count - 1) as f64;
    (0..count).map(|i| min + step * i as f64).collect()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_graph_mode_default_is_off() {
        assert_eq!(GraphState::default().mode, GraphMode::Off);
    }

    #[test]
    fn test_compute_ticks_basic() {
        let ticks = compute_ticks(0.0, 10.0, 5);
        assert_eq!(ticks.len(), 5);
        assert!((ticks[0] - 0.0).abs() < 1e-10);
        assert!((ticks[4] - 10.0).abs() < 1e-10);
        assert!((ticks[2] - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_compute_ticks_single() {
        let ticks = compute_ticks(5.0, 5.0, 1);
        assert_eq!(ticks, vec![5.0]);
    }

    #[test]
    fn test_graph_display_modes_differ() {
        assert_ne!(GraphDisplayMode::Minimal, GraphDisplayMode::Full);
    }
}
