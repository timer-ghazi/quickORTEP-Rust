#[derive(Debug, Clone)]
pub struct NormalMode {
    pub frequency: f64,
    pub reduced_mass: f64,
    pub force_constant: f64,
    pub ir_intensity: f64,
    pub displacements: Vec<(f64, f64, f64)>,
}

impl NormalMode {
    pub fn is_imaginary(&self) -> bool { self.frequency < 0.0 }
}

#[derive(Debug, Clone, Default)]
pub struct FrequencyData {
    pub modes: Vec<NormalMode>,
}

impl FrequencyData {
    pub fn new() -> Self { Self::default() }
    pub fn mode_count(&self) -> usize { self.modes.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_imaginary() {
        let m = NormalMode { frequency: -234.09, reduced_mass: 2.42, force_constant: 0.078, ir_intensity: 0.65, displacements: vec![] };
        assert!(m.is_imaginary());
    }

    #[test]
    fn test_real() {
        let m = NormalMode { frequency: 445.4, reduced_mass: 12.7, force_constant: 1.49, ir_intensity: 17.2, displacements: vec![] };
        assert!(!m.is_imaginary());
    }

    #[test]
    fn test_freq_data() {
        let mut fd = FrequencyData::new();
        assert_eq!(fd.mode_count(), 0);
        fd.modes.push(NormalMode { frequency: 100.0, reduced_mass: 1.0, force_constant: 0.1, ir_intensity: 0.5, displacements: vec![] });
        assert_eq!(fd.mode_count(), 1);
    }
}
