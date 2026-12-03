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

    // Visual effects
    ToggleFog,
    AdjustFogDensity { delta: f64 },
    Cycle3DEffects,
    CycleTheme,
    /// `z`: dim every atom outside the selection; if something is dimmed
    /// already, undim everything instead.
    FocusSelection,
    /// `Z`: dim the selected atoms (added to those already dimmed).
    DimSelection,

    // Graph
    CycleGraph,
    ToggleGraphSize,

    // Export
    ExportSvg,
    ExportXyz,
    ExportGraphData,

    // Orientation
    StandardOrientation,
    StandardOrientationAllFrames,

    // Bond editing
    CycleBondType,
    ToggleBond,
    ToggleBondPropagation,
    ClearBondEdits,

    // Bond manipulation mode
    EnterBondManip,
    ExitBondManip,
    CancelBondManip,
    ConfirmBondManip,
    DenyBondManip,

    // Display
    ToggleGrid,
    ToggleAxes,

    // File
    ReloadFile,

    // Normal modes
    ToggleVectors,
    NextMode,
    PrevMode,
    AdjustVectorScale { delta: f64 },

    // Animation
    ToggleTrajectoryAnimation,
    ToggleModeAnimation,
    AnimationFaster,
    AnimationSlower,
    AnimationAmplitudeUp,
    AnimationAmplitudeDown,

    Quit,
    Redraw,
}
