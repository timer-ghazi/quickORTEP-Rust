use crate::command::{Axis, Command};

pub fn keysym_to_command(
    keysym: u32,
    shift: bool,
    rotation_deg: f64,
    pan_px: f64,
    zoom_factor: f64,
) -> Option<Command> {
    const XK_H: u32 = 0x68;
    const XK_J: u32 = 0x6a;
    const XK_K: u32 = 0x6b;
    const XK_L: u32 = 0x6c;
    const XK_U: u32 = 0x75;
    const XK_O: u32 = 0x6f;
    const XK_N: u32 = 0x6e;
    const XK_M: u32 = 0x6d;
    const XK_D: u32 = 0x64;
    const XK_Q: u32 = 0x71;
    const XK_R: u32 = 0x72;
    const XK_F_UPPER: u32 = 0x46;
    const XK_BRACKET_LEFT: u32 = 0x5b;
    const XK_BRACKET_RIGHT: u32 = 0x5d;
    const XK_BRACE_LEFT: u32 = 0x7b;
    const XK_BRACE_RIGHT: u32 = 0x7d;
    const XK_MINUS: u32 = 0x2d;
    const XK_EQUAL: u32 = 0x3d;
    const XK_ESCAPE: u32 = 0xff1b;
    const XK_LEFT: u32 = 0xff51;
    const XK_UP: u32 = 0xff52;
    const XK_RIGHT: u32 = 0xff53;
    const XK_DOWN: u32 = 0xff54;
    const XK_NUMBERSIGN: u32 = 0x23;
    const XK_H_UPPER: u32 = 0x48;
    const XK_J_UPPER: u32 = 0x4a;
    const XK_K_UPPER: u32 = 0x4b;
    const XK_L_UPPER: u32 = 0x4c;
    const XK_C: u32 = 0x63;
    const XK_C_UPPER: u32 = 0x43;
    const XK_QUESTION: u32 = 0x3f;
    const XK_F_LOWER: u32 = 0x66;
    const XK_3: u32 = 0x33;
    const XK_P: u32 = 0x70;
    const XK_PAREN_LEFT: u32 = 0x28;
    const XK_PAREN_RIGHT: u32 = 0x29;
    const XK_T_LOWER: u32 = 0x74;
    const XK_S: u32 = 0x73;
    const XK_X: u32 = 0x78;
    const XK_E_LOWER: u32 = 0x65;
    const XK_B_LOWER: u32 = 0x62;
    const XK_B_UPPER: u32 = 0x42;
    const XK_P_UPPER: u32 = 0x50;
    const XK_G: u32 = 0x67;
    const XK_G_UPPER: u32 = 0x47;
    const XK_A: u32 = 0x61;
    const XK_R_UPPER: u32 = 0x52;
    const XK_W: u32 = 0x77;
    const XK_T_UPPER: u32 = 0x54;
    const XK_V: u32 = 0x76;
    const XK_COMMA: u32 = 0x2c;
    const XK_PERIOD: u32 = 0x2e;
    const XK_LESS: u32 = 0x3c;
    const XK_GREATER: u32 = 0x3e;
    const XK_SPACE: u32 = 0x20;
    const XK_V_UPPER: u32 = 0x56;
    const XK_1: u32 = 0x31;
    const XK_2: u32 = 0x32;
    const XK_4: u32 = 0x34;
    const XK_5: u32 = 0x35;

    match keysym {
        XK_H if !shift => Some(Command::Rotate { axis: Axis::Y, degrees: -rotation_deg }),
        XK_L if !shift => Some(Command::Rotate { axis: Axis::Y, degrees: rotation_deg }),
        XK_J if !shift => Some(Command::Rotate { axis: Axis::X, degrees: rotation_deg }),
        XK_K if !shift => Some(Command::Rotate { axis: Axis::X, degrees: -rotation_deg }),
        XK_U => Some(Command::Rotate { axis: Axis::Z, degrees: -rotation_deg }),
        XK_O => Some(Command::Rotate { axis: Axis::Z, degrees: rotation_deg }),

        XK_LEFT if !shift => Some(Command::Rotate { axis: Axis::Y, degrees: -rotation_deg }),
        XK_RIGHT if !shift => Some(Command::Rotate { axis: Axis::Y, degrees: rotation_deg }),
        XK_DOWN if !shift => Some(Command::Rotate { axis: Axis::X, degrees: rotation_deg }),
        XK_UP if !shift => Some(Command::Rotate { axis: Axis::X, degrees: -rotation_deg }),
        XK_LEFT if shift => Some(Command::Pan { dx: -pan_px, dy: 0.0 }),
        XK_RIGHT if shift => Some(Command::Pan { dx: pan_px, dy: 0.0 }),
        XK_DOWN if shift => Some(Command::Pan { dx: 0.0, dy: pan_px }),
        XK_UP if shift => Some(Command::Pan { dx: 0.0, dy: -pan_px }),

        XK_H_UPPER => Some(Command::Pan { dx: -pan_px, dy: 0.0 }),
        XK_L_UPPER => Some(Command::Pan { dx: pan_px, dy: 0.0 }),
        XK_J_UPPER => Some(Command::Pan { dx: 0.0, dy: pan_px }),
        XK_K_UPPER => Some(Command::Pan { dx: 0.0, dy: -pan_px }),

        XK_N => Some(Command::Zoom { factor: zoom_factor }),
        XK_M => Some(Command::Zoom { factor: 1.0 / zoom_factor }),

        XK_D => Some(Command::ToggleHydrogens),
        XK_NUMBERSIGN => Some(Command::ToggleLabels),

        XK_BRACKET_RIGHT => Some(Command::NextFrame),
        XK_BRACKET_LEFT => Some(Command::PrevFrame),
        XK_BRACE_RIGHT => Some(Command::LastFrame),
        XK_BRACE_LEFT => Some(Command::FirstFrame),
        XK_EQUAL => Some(Command::GoToMaxEnergy),
        XK_MINUS => Some(Command::GoToMinEnergy),

        XK_F_UPPER => Some(Command::FitToWindow),
        XK_R if !shift => Some(Command::ResetView),

        XK_Q | XK_ESCAPE => Some(Command::Quit),

        XK_C => Some(Command::ClearBondEdits),
        XK_C_UPPER => Some(Command::CycleTheme),
        XK_QUESTION => Some(Command::ToggleHelp),

        XK_F_LOWER => Some(Command::ToggleFog),
        XK_PAREN_LEFT => Some(Command::AdjustFogDensity { delta: -0.1 }),
        XK_PAREN_RIGHT => Some(Command::AdjustFogDensity { delta: 0.1 }),
        XK_3 => Some(Command::Cycle3DEffects),
        XK_T_LOWER => Some(Command::StandardOrientation),
        XK_T_UPPER => Some(Command::StandardOrientationAllFrames),
        XK_P => Some(Command::CycleGraph),

        XK_S => Some(Command::ExportSvg),
        XK_X => Some(Command::ExportXyz),
        XK_W => Some(Command::ExportGraphData),

        XK_E_LOWER => Some(Command::EnterBondManip),
        XK_B_LOWER => Some(Command::CycleBondType),
        XK_B_UPPER => Some(Command::ToggleBond),
        XK_P_UPPER => Some(Command::ToggleBondPropagation),
        XK_G => Some(Command::ToggleGrid),
        XK_G_UPPER => Some(Command::ToggleGraphSize),
        XK_A => Some(Command::ToggleAxes),
        XK_R_UPPER => Some(Command::ReloadFile),

        XK_V => Some(Command::ToggleVectors),
        XK_COMMA => Some(Command::PrevMode),
        XK_PERIOD => Some(Command::NextMode),
        XK_LESS => Some(Command::AdjustVectorScale { delta: -0.2 }),
        XK_GREATER => Some(Command::AdjustVectorScale { delta: 0.2 }),

        XK_SPACE => Some(Command::ToggleTrajectoryAnimation),
        XK_V_UPPER => Some(Command::ToggleModeAnimation),
        XK_1 => Some(Command::AnimationSlower),
        XK_2 => Some(Command::AnimationFaster),
        XK_4 => Some(Command::AnimationAmplitudeDown),
        XK_5 => Some(Command::AnimationAmplitudeUp),

        _ => None,
    }
}

/// Key handling for bond manipulation mode.
///
/// When `confirming` is true, only Y/N/Escape are recognised.
/// Otherwise, E exits (with confirm prompt) and Escape cancels.
pub fn keysym_to_manip_command(keysym: u32, confirming: bool) -> Option<Command> {
    const XK_E_LOWER: u32 = 0x65;
    const XK_Y_LOWER: u32 = 0x79;
    const XK_N_LOWER: u32 = 0x6e;
    const XK_ESCAPE: u32 = 0xff1b;

    if confirming {
        return match keysym {
            XK_Y_LOWER => Some(Command::ConfirmBondManip),
            XK_N_LOWER | XK_ESCAPE => Some(Command::DenyBondManip),
            _ => None,
        };
    }
    match keysym {
        XK_E_LOWER => Some(Command::ExitBondManip),
        XK_ESCAPE => Some(Command::CancelBondManip),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rotation_hjkl() {
        assert!(matches!(keysym_to_command(0x68, false, 5.0, 10.0, 1.05), Some(Command::Rotate { axis: Axis::Y, degrees }) if degrees < 0.0));
        assert!(matches!(keysym_to_command(0x6c, false, 5.0, 10.0, 1.05), Some(Command::Rotate { axis: Axis::Y, degrees }) if degrees > 0.0));
        assert!(matches!(keysym_to_command(0x6a, false, 5.0, 10.0, 1.05), Some(Command::Rotate { axis: Axis::X, degrees }) if degrees > 0.0));
        assert!(matches!(keysym_to_command(0x6b, false, 5.0, 10.0, 1.05), Some(Command::Rotate { axis: Axis::X, degrees }) if degrees < 0.0));
    }

    #[test]
    fn test_rotation_uo() {
        assert!(matches!(keysym_to_command(0x75, false, 5.0, 10.0, 1.05), Some(Command::Rotate { axis: Axis::Z, .. })));
        assert!(matches!(keysym_to_command(0x6f, false, 5.0, 10.0, 1.05), Some(Command::Rotate { axis: Axis::Z, .. })));
    }

    #[test]
    fn test_pan_shifted() {
        assert!(matches!(keysym_to_command(0x48, false, 5.0, 10.0, 1.05), Some(Command::Pan { dx, .. }) if dx < 0.0));
        assert!(matches!(keysym_to_command(0x4c, false, 5.0, 10.0, 1.05), Some(Command::Pan { dx, .. }) if dx > 0.0));
    }

    #[test]
    fn test_zoom() {
        assert!(matches!(keysym_to_command(0x6e, false, 5.0, 10.0, 1.05), Some(Command::Zoom { factor }) if factor > 1.0));
        assert!(matches!(keysym_to_command(0x6d, false, 5.0, 10.0, 1.05), Some(Command::Zoom { factor }) if factor < 1.0));
    }

    #[test]
    fn test_trajectory_navigation() {
        assert!(matches!(keysym_to_command(0x5d, false, 5.0, 10.0, 1.05), Some(Command::NextFrame)));
        assert!(matches!(keysym_to_command(0x5b, false, 5.0, 10.0, 1.05), Some(Command::PrevFrame)));
        assert!(matches!(keysym_to_command(0x7d, false, 5.0, 10.0, 1.05), Some(Command::LastFrame)));
        assert!(matches!(keysym_to_command(0x7b, false, 5.0, 10.0, 1.05), Some(Command::FirstFrame)));
    }

    #[test]
    fn test_quit() {
        assert!(matches!(keysym_to_command(0x71, false, 5.0, 10.0, 1.05), Some(Command::Quit)));
        assert!(matches!(keysym_to_command(0xff1b, false, 5.0, 10.0, 1.05), Some(Command::Quit)));
    }

    #[test]
    fn test_animation_keys() {
        assert!(matches!(keysym_to_command(0x20, false, 5.0, 10.0, 1.05), Some(Command::ToggleTrajectoryAnimation)));
        assert!(matches!(keysym_to_command(0x56, false, 5.0, 10.0, 1.05), Some(Command::ToggleModeAnimation)));
        assert!(matches!(keysym_to_command(0x31, false, 5.0, 10.0, 1.05), Some(Command::AnimationSlower)));
        assert!(matches!(keysym_to_command(0x32, false, 5.0, 10.0, 1.05), Some(Command::AnimationFaster)));
    }

    #[test]
    fn test_unknown_key() {
        assert!(keysym_to_command(0x9999, false, 5.0, 10.0, 1.05).is_none());
    }

    #[test]
    fn test_arrow_keys() {
        assert!(matches!(keysym_to_command(0xff51, false, 5.0, 10.0, 1.05), Some(Command::Rotate { axis: Axis::Y, .. })));
        assert!(matches!(keysym_to_command(0xff51, true, 5.0, 10.0, 1.05), Some(Command::Pan { .. })));
    }

    #[test]
    fn test_bond_manip_key() {
        assert!(matches!(keysym_to_command(0x65, false, 5.0, 10.0, 1.05), Some(Command::EnterBondManip)));
    }

    #[test]
    fn test_manip_mode_e_exits() {
        assert!(matches!(keysym_to_manip_command(0x65, false), Some(Command::ExitBondManip)));
    }

    #[test]
    fn test_manip_mode_escape_cancels() {
        assert!(matches!(keysym_to_manip_command(0xff1b, false), Some(Command::CancelBondManip)));
    }

    #[test]
    fn test_manip_confirm_y() {
        assert!(matches!(keysym_to_manip_command(0x79, true), Some(Command::ConfirmBondManip)));
    }

    #[test]
    fn test_manip_confirm_n() {
        assert!(matches!(keysym_to_manip_command(0x6e, true), Some(Command::DenyBondManip)));
    }

    #[test]
    fn test_manip_mode_ignores_other_keys() {
        assert!(keysym_to_manip_command(0x68, false).is_none());
    }
}
