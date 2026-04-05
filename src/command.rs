use crate::ui::selection::SelectMode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Axis {
    X,
    Y,
    Z,
}

#[derive(Debug, Clone)]
pub enum Command {
    Rotate { axis: Axis, degrees: f64 },
    Pan { dx: f64, dy: f64 },
    Zoom { factor: f64 },
    FitToWindow,
    ResetView,
    ToggleHydrogens,
    ToggleLabels,
    Select { x: f64, y: f64, mode: SelectMode },
    ClearSelection,
    NextFrame,
    PrevFrame,
    FirstFrame,
    LastFrame,
    GoToMinEnergy,
    GoToMaxEnergy,
    ToggleHelp,
    Quit,
    Redraw,
}
