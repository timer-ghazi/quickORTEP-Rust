use std::collections::HashMap;
use super::atom::Atom;
use super::molecule::Molecule;
use crate::parsers::TrajectoryMetadata;

/// Energy unit for display/conversion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnergyUnit {
    Hartree,
    KcalPerMol,
    KjPerMol,
    Ev,
}

impl EnergyUnit {
    /// Conversion factor FROM Hartree TO this unit.
    pub fn to_hartree_factor(self) -> f64 {
        match self {
            EnergyUnit::Hartree => 1.0,
            EnergyUnit::KcalPerMol => 627.5094740631,
            EnergyUnit::KjPerMol => 2625.4996394799,
            EnergyUnit::Ev => 27.211386245988,
        }
    }
}

/// Multi-frame trajectory with lazy loading and caching.
pub struct Trajectory {
    raw_frames: Vec<String>,
    pub metadata: TrajectoryMetadata,
    cache: HashMap<usize, Molecule>,
    pub file_path: String,
}

impl Trajectory {
    /// Create a trajectory from parsed data.
    pub fn new(raw_frames: Vec<String>, metadata: TrajectoryMetadata, file_path: &str) -> Self {
        Self {
            raw_frames,
            metadata,
            cache: HashMap::new(),
            file_path: file_path.to_string(),
        }
    }

    /// Number of frames.
    pub fn frame_count(&self) -> usize {
        self.raw_frames.len()
    }

    /// Get a molecule for the given frame index. Parses lazily and caches.
    pub fn get_frame(&mut self, index: usize) -> Result<&Molecule, String> {
        if index >= self.raw_frames.len() {
            return Err(format!(
                "Frame index {} out of range (0..{})",
                index,
                self.raw_frames.len()
            ));
        }

        if !self.cache.contains_key(&index) {
            let coord_unit = self.metadata.extra.get("coord").map(|s| s.as_str());
            let mol = parse_xyz_frame(&self.raw_frames[index], index, &self.file_path, coord_unit)?;
            self.cache.insert(index, mol);
        }

        Ok(self.cache.get(&index).unwrap())
    }

    /// Get a cloned molecule for the given frame (useful when you need ownership).
    pub fn get_frame_cloned(&mut self, index: usize) -> Result<Molecule, String> {
        self.get_frame(index)?;
        Ok(self.cache.get(&index).unwrap().clone())
    }

    /// Get energy for a specific frame (from metadata, not from parsing).
    pub fn energy(&self, index: usize) -> Option<f64> {
        self.metadata.energies.get(index).copied().flatten()
    }

    /// Get all energies converted to the specified unit, relative to the minimum.
    pub fn energy_trajectory(&self, unit: EnergyUnit) -> Vec<Option<f64>> {
        let factor = unit.to_hartree_factor();

        // Find minimum energy for normalization
        let min_energy = self
            .metadata
            .energies
            .iter()
            .filter_map(|e| *e)
            .fold(f64::INFINITY, f64::min);

        if min_energy.is_infinite() {
            // No energies available
            return self.metadata.energies.clone();
        }

        self.metadata
            .energies
            .iter()
            .map(|e| e.map(|val| (val - min_energy) * factor))
            .collect()
    }

    /// Index of the frame with the lowest energy (non-finite energies ignored).
    pub fn min_energy_frame(&self) -> Option<usize> {
        self.metadata
            .energies
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.filter(|v| v.is_finite()).map(|val| (i, val)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Index of the frame with the highest energy (non-finite energies ignored).
    pub fn max_energy_frame(&self) -> Option<usize> {
        self.metadata
            .energies
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.filter(|v| v.is_finite()).map(|val| (i, val)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Compute bond length between two atoms across all frames.
    /// Indices are 0-based.
    pub fn bond_length_trajectory(&mut self, a1: usize, a2: usize) -> Vec<Option<f64>> {
        let n = self.frame_count();
        let mut result = Vec::with_capacity(n);
        for i in 0..n {
            let val = if let Ok(mol) = self.get_frame(i) {
                if a1 < mol.atoms.len() && a2 < mol.atoms.len() {
                    Some(crate::chem::geometry::distance(&mol.atoms[a1], &mol.atoms[a2]))
                } else {
                    None
                }
            } else {
                None
            };
            result.push(val);
        }
        result
    }

    /// Compute angle at atom b across all frames.
    /// Indices are 0-based.
    pub fn angle_trajectory(&mut self, a: usize, b: usize, c: usize) -> Vec<Option<f64>> {
        let n = self.frame_count();
        let mut result = Vec::with_capacity(n);
        for i in 0..n {
            let val = if let Ok(mol) = self.get_frame(i) {
                if a < mol.atoms.len() && b < mol.atoms.len() && c < mol.atoms.len() {
                    Some(crate::chem::geometry::angle(&mol.atoms[a], &mol.atoms[b], &mol.atoms[c]))
                } else {
                    None
                }
            } else {
                None
            };
            result.push(val);
        }
        result
    }

    /// Compute dihedral angle across all frames.
    /// Indices are 0-based.
    pub fn dihedral_trajectory(&mut self, a: usize, b: usize, c: usize, d: usize) -> Vec<Option<f64>> {
        let n = self.frame_count();
        let mut result = Vec::with_capacity(n);
        for i in 0..n {
            let val = if let Ok(mol) = self.get_frame(i) {
                if a < mol.atoms.len() && b < mol.atoms.len() && c < mol.atoms.len() && d < mol.atoms.len() {
                    Some(crate::chem::geometry::dihedral(&mol.atoms[a], &mol.atoms[b], &mol.atoms[c], &mol.atoms[d]))
                } else {
                    None
                }
            } else {
                None
            };
            result.push(val);
        }
        result
    }

    /// Clear the frame cache (useful after file reload).
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Write a molecule back into the cache for a given frame index.
    /// Ignores out-of-range indices silently.
    pub fn update_frame(&mut self, index: usize, mol: Molecule) {
        if index < self.raw_frames.len() {
            self.cache.insert(index, mol);
        }
    }
}

/// Return the scale factor to convert from the given unit to Angstroms.
fn coordinate_scale_factor(unit: &str) -> f64 {
    match unit.to_lowercase().as_str() {
        "bohr" | "au" => 0.529177249,
        "pm" | "picometer" | "picometers" => 0.01,
        "nm" | "nanometer" | "nanometers" => 10.0,
        "ang" | "angstrom" | "angstroms" => 1.0,
        _ => 1.0,
    }
}

/// Parse a single raw XYZ frame text into a Molecule.
///
/// Expected format:
///   line 0: atom_count
///   line 1: comment
///   lines 2..2+count: "Symbol  x  y  z"
fn parse_xyz_frame(
    raw: &str,
    frame_index: usize,
    file_path: &str,
    coord_unit: Option<&str>,
) -> Result<Molecule, String> {
    let lines: Vec<&str> = raw.lines().collect();
    if lines.len() < 2 {
        return Err(format!("Frame {} has too few lines", frame_index));
    }

    let scale = coord_unit.map(coordinate_scale_factor).unwrap_or(1.0);

    let atom_count: usize = lines[0]
        .trim()
        .parse()
        .map_err(|_| format!("Invalid atom count in frame {}: '{}'", frame_index, lines[0]))?;

    let comment = lines[1].to_string();

    if lines.len() - 2 < atom_count {
        return Err(format!(
            "Frame {} claims {} atoms but has only {} atom lines",
            frame_index,
            atom_count,
            lines.len() - 2
        ));
    }

    let mut atoms = Vec::with_capacity(atom_count);
    for i in 0..atom_count {
        let line = lines[2 + i];
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 4 {
            return Err(format!(
                "Invalid atom line in frame {}: '{}'",
                frame_index, line
            ));
        }

        let symbol = tokens[0].to_string();
        let x: f64 = tokens[1]
            .parse()
            .map_err(|_| format!("Invalid x in frame {}: '{}'", frame_index, tokens[1]))?;
        let y: f64 = tokens[2]
            .parse()
            .map_err(|_| format!("Invalid y in frame {}: '{}'", frame_index, tokens[2]))?;
        let z: f64 = tokens[3]
            .parse()
            .map_err(|_| format!("Invalid z in frame {}: '{}'", frame_index, tokens[3]))?;

        atoms.push(Atom::new(&symbol, x * scale, y * scale, z * scale));
    }

    let file_name = std::path::Path::new(file_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(file_path)
        .to_string();

    let mut mol = Molecule::from_atoms(&comment, atoms);
    mol.comment = Some(comment);
    mol.file_name = Some(file_name);
    mol.frame_number = Some(frame_index);

    Ok(mol)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers;

    fn load_test_trajectory(name: &str) -> Trajectory {
        let path = format!(
            "{}/test_data/{}",
            env!("CARGO_MANIFEST_DIR"),
            name
        );
        let result = parsers::load_file(&path).unwrap();
        Trajectory::new(result.raw_frames, result.metadata, &path)
    }

    #[test]
    fn test_trajectory_single_frame() {
        let mut traj = load_test_trajectory("water.xyz");
        assert_eq!(traj.frame_count(), 1);

        let mol = traj.get_frame(0).unwrap();
        assert_eq!(mol.atom_count(), 3);
        assert_eq!(mol.atoms[0].symbol, "O");
        assert_eq!(mol.atoms[1].symbol, "H");
        assert_eq!(mol.atoms[2].symbol, "H");
    }

    #[test]
    fn test_trajectory_coordinates() {
        let mut traj = load_test_trajectory("water.xyz");
        let mol = traj.get_frame(0).unwrap();

        assert!((mol.atoms[0].x - 0.0).abs() < 1e-4);
        assert!((mol.atoms[0].y - 0.0).abs() < 1e-4);
        assert!((mol.atoms[0].z - 0.1173).abs() < 1e-4);
    }

    #[test]
    fn test_trajectory_multi_frame() {
        let mut traj = load_test_trajectory("trajectory.xyz");
        assert_eq!(traj.frame_count(), 3);

        let mol2 = traj.get_frame(2).unwrap();
        assert_eq!(mol2.atom_count(), 3);

        let mol0 = traj.get_frame(0).unwrap();
        assert_eq!(mol0.atom_count(), 3);
    }

    #[test]
    fn test_trajectory_caching() {
        let mut traj = load_test_trajectory("trajectory.xyz");

        let _ = traj.get_frame(0).unwrap();
        let mol = traj.get_frame(0).unwrap();
        assert_eq!(mol.atom_count(), 3);
    }

    #[test]
    fn test_trajectory_out_of_range() {
        let mut traj = load_test_trajectory("water.xyz");
        assert!(traj.get_frame(1).is_err());
        assert!(traj.get_frame(100).is_err());
    }

    #[test]
    fn test_trajectory_energy() {
        let traj = load_test_trajectory("trajectory.xyz");
        assert!((traj.energy(0).unwrap() - (-76.0)).abs() < 1e-6);
        assert!((traj.energy(1).unwrap() - (-76.05)).abs() < 1e-6);
        assert!((traj.energy(2).unwrap() - (-76.04)).abs() < 1e-6);
    }

    #[test]
    fn test_trajectory_no_energy() {
        let traj = load_test_trajectory("water.xyz");
        assert_eq!(traj.energy(0), None);
    }

    #[test]
    fn test_energy_trajectory_kcal() {
        let traj = load_test_trajectory("trajectory.xyz");
        let energies = traj.energy_trajectory(EnergyUnit::KcalPerMol);

        // Frame 1 has the lowest energy (-76.05), so it should be 0.0
        assert!((energies[1].unwrap() - 0.0).abs() < 1e-6);

        // Frame 0 is -76.0, so delta = 0.05 Hartree = 0.05 * 627.509 = ~31.375 kcal/mol
        assert!((energies[0].unwrap() - 31.375).abs() < 0.5);

        // Frame 2 is -76.04, so delta = 0.01 Hartree = ~6.275 kcal/mol
        assert!((energies[2].unwrap() - 6.275).abs() < 0.1);
    }

    #[test]
    fn test_min_max_energy_frame() {
        let traj = load_test_trajectory("trajectory.xyz");
        assert_eq!(traj.min_energy_frame(), Some(1)); // -76.05 is lowest
        assert_eq!(traj.max_energy_frame(), Some(0)); // -76.0 is highest
    }

    #[test]
    fn test_min_max_energy_frame_ignore_non_finite() {
        let mut meta = TrajectoryMetadata::new("xyz");
        meta.energies = vec![Some(f64::NAN), Some(-2.0), None, Some(f64::INFINITY), Some(-1.0), Some(f64::NEG_INFINITY)];
        let traj = Trajectory::new(vec![String::new(); 6], meta, "x.xyz");
        assert_eq!(traj.min_energy_frame(), Some(1));
        assert_eq!(traj.max_energy_frame(), Some(4));
        let mut meta = TrajectoryMetadata::new("xyz");
        meta.energies = vec![Some(f64::NAN)];
        let traj = Trajectory::new(vec![String::new()], meta, "x.xyz");
        assert_eq!(traj.min_energy_frame(), None);
    }

    #[test]
    fn test_huge_atom_count_is_an_error_not_a_panic() {
        let frame = format!("{}\ncomment\nH 0 0 0", usize::MAX);
        assert!(parse_xyz_frame(&frame, 0, "x.xyz", None).is_err());
    }

    #[test]
    fn test_get_frame_cloned() {
        let mut traj = load_test_trajectory("water.xyz");
        let mol = traj.get_frame_cloned(0).unwrap();
        assert_eq!(mol.atom_count(), 3);
        assert_eq!(mol.frame_number, Some(0));
    }

    #[test]
    fn test_molecule_metadata() {
        let mut traj = load_test_trajectory("ethanol.xyz");
        let mol = traj.get_frame(0).unwrap();
        assert_eq!(mol.frame_number, Some(0));
        assert!(mol.file_name.as_deref().unwrap().contains("ethanol.xyz"));
        assert!(mol.comment.is_some());
    }

    #[test]
    fn test_clear_cache() {
        let mut traj = load_test_trajectory("trajectory.xyz");
        let _ = traj.get_frame(0).unwrap();
        traj.clear_cache();
        let mol = traj.get_frame(0).unwrap();
        assert_eq!(mol.atom_count(), 3);
    }

    #[test]
    fn test_bohr_coordinate_conversion() {
        let mut traj = load_test_trajectory("water_bohr.xyz");
        let mol = traj.get_frame(0).unwrap();
        assert_eq!(mol.atom_count(), 3);

        // After Bohr->Angstrom conversion, coordinates should match water.xyz
        assert!((mol.atoms[0].x - 0.0).abs() < 0.01, "O x: {}", mol.atoms[0].x);
        assert!((mol.atoms[0].y - 0.0).abs() < 0.01, "O y: {}", mol.atoms[0].y);
        assert!((mol.atoms[0].z - 0.1173).abs() < 0.01,
            "O z should be ~0.1173 Angstrom, got {}", mol.atoms[0].z);

        assert!((mol.atoms[1].y - 0.7572).abs() < 0.01,
            "H y should be ~0.7572 Angstrom, got {}", mol.atoms[1].y);
        assert!((mol.atoms[1].z - (-0.4692)).abs() < 0.01,
            "H z should be ~-0.4692 Angstrom, got {}", mol.atoms[1].z);
    }

    #[test]
    fn test_angstrom_coordinates_unchanged() {
        let mut traj = load_test_trajectory("water.xyz");
        let mol = traj.get_frame(0).unwrap();
        assert!((mol.atoms[0].z - 0.1173).abs() < 1e-4,
            "Angstrom coords should be unchanged: {}", mol.atoms[0].z);
    }

    #[test]
    fn test_update_frame() {
        let mut traj = load_test_trajectory("trajectory.xyz");
        let mut mol = traj.get_frame_cloned(0).unwrap();
        mol.atoms[0].x = 999.0;
        traj.update_frame(0, mol);
        let updated = traj.get_frame(0).unwrap();
        assert!((updated.atoms[0].x - 999.0).abs() < 1e-10);
    }

    #[test]
    fn test_update_frame_out_of_range() {
        let mut traj = load_test_trajectory("water.xyz");
        let mol = traj.get_frame_cloned(0).unwrap();
        // Should not panic, just ignore
        traj.update_frame(999, mol);
        assert_eq!(traj.frame_count(), 1);
    }
}
