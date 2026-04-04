use std::collections::HashMap;
use super::atom::Atom;

/// A molecule: a collection of atoms with metadata.
#[derive(Debug, Clone)]
pub struct Molecule {
    pub title: String,
    pub atoms: Vec<Atom>,
    /// NxN adjacency matrix. bond_matrix[i][j] = 1.0 means bonded.
    /// Empty until bond detection runs.
    pub bond_matrix: Vec<Vec<f64>>,
    /// Connected component fragments. Empty until fragment detection runs.
    pub fragments: HashMap<usize, Vec<usize>>,

    // Metadata from file parsing
    pub comment: Option<String>,
    pub energy: Option<f64>,
    pub file_name: Option<String>,
    pub frame_number: Option<usize>,
    pub metadata: HashMap<String, f64>,
}

impl Molecule {
    /// Create an empty molecule.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            atoms: Vec::new(),
            bond_matrix: Vec::new(),
            fragments: HashMap::new(),
            comment: None,
            energy: None,
            file_name: None,
            frame_number: None,
            metadata: HashMap::new(),
        }
    }

    /// Create a molecule from a list of atoms.
    pub fn from_atoms(title: &str, atoms: Vec<Atom>) -> Self {
        let n = atoms.len();
        let bond_matrix = vec![vec![0.0; n]; n];
        Self {
            title: title.to_string(),
            atoms,
            bond_matrix,
            fragments: HashMap::new(),
            comment: None,
            energy: None,
            file_name: None,
            frame_number: None,
            metadata: HashMap::new(),
        }
    }

    /// Number of atoms.
    pub fn atom_count(&self) -> usize {
        self.atoms.len()
    }

    /// Add an atom. Does NOT resize bond_matrix — call `init_bond_matrix()`
    /// after adding all atoms.
    pub fn add_atom(&mut self, atom: Atom) {
        self.atoms.push(atom);
    }

    /// Initialize (or reinitialize) the bond matrix to NxN zeros.
    pub fn init_bond_matrix(&mut self) {
        let n = self.atoms.len();
        self.bond_matrix = vec![vec![0.0; n]; n];
    }

    /// Geometric center (mean of all atom positions).
    pub fn center(&self) -> [f64; 3] {
        if self.atoms.is_empty() {
            return [0.0, 0.0, 0.0];
        }
        let n = self.atoms.len() as f64;
        let mut cx = 0.0;
        let mut cy = 0.0;
        let mut cz = 0.0;
        for atom in &self.atoms {
            cx += atom.x;
            cy += atom.y;
            cz += atom.z;
        }
        [cx / n, cy / n, cz / n]
    }

    /// Translate all atoms so the geometric center is at the origin.
    pub fn center_at_origin(&mut self) {
        let [cx, cy, cz] = self.center();
        for atom in &mut self.atoms {
            atom.x -= cx;
            atom.y -= cy;
            atom.z -= cz;
        }
    }

    /// Compute the NxN pairwise distance matrix.
    #[allow(clippy::needless_range_loop)]
    pub fn distance_matrix(&self) -> Vec<Vec<f64>> {
        let n = self.atoms.len();
        let mut dmat = vec![vec![0.0; n]; n];
        for i in 0..n {
            for j in (i + 1)..n {
                let d = self.atoms[i].distance_to(&self.atoms[j]);
                dmat[i][j] = d;
                dmat[j][i] = d;
            }
        }
        dmat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn water() -> Molecule {
        let atoms = vec![
            Atom::new("O", 0.0000, 0.0000, 0.1173),
            Atom::new("H", 0.0000, 0.7572, -0.4692),
            Atom::new("H", 0.0000, -0.7572, -0.4692),
        ];
        Molecule::from_atoms("water", atoms)
    }

    #[test]
    fn test_new_molecule() {
        let mol = Molecule::new("test");
        assert_eq!(mol.title, "test");
        assert_eq!(mol.atom_count(), 0);
        assert!(mol.bond_matrix.is_empty());
    }

    #[test]
    fn test_from_atoms() {
        let mol = water();
        assert_eq!(mol.atom_count(), 3);
        assert_eq!(mol.bond_matrix.len(), 3);
        assert_eq!(mol.bond_matrix[0].len(), 3);
        assert_eq!(mol.bond_matrix[0][1], 0.0);
    }

    #[test]
    fn test_add_atom_and_init() {
        let mut mol = Molecule::new("methane");
        mol.add_atom(Atom::new("C", 0.0, 0.0, 0.0));
        mol.add_atom(Atom::new("H", 1.0, 0.0, 0.0));
        mol.init_bond_matrix();
        assert_eq!(mol.atom_count(), 2);
        assert_eq!(mol.bond_matrix.len(), 2);
    }

    #[test]
    fn test_center() {
        let mol = water();
        let c = mol.center();
        assert!((c[0] - 0.0).abs() < 1e-10);
        assert!((c[1] - 0.0).abs() < 1e-10);
        assert!((c[2] - (-0.2737)).abs() < 0.001);
    }

    #[test]
    fn test_center_at_origin() {
        let mut mol = water();
        mol.center_at_origin();
        let c = mol.center();
        assert!((c[0]).abs() < 1e-10);
        assert!((c[1]).abs() < 1e-10);
        assert!((c[2]).abs() < 1e-10);
    }

    #[test]
    fn test_center_empty() {
        let mol = Molecule::new("empty");
        assert_eq!(mol.center(), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn test_distance_matrix() {
        let atoms = vec![
            Atom::new("H", 0.0, 0.0, 0.0),
            Atom::new("H", 1.0, 0.0, 0.0),
            Atom::new("H", 0.0, 1.0, 0.0),
        ];
        let mol = Molecule::from_atoms("test", atoms);
        let dmat = mol.distance_matrix();
        assert_eq!(dmat[0][0], 0.0);
        assert!((dmat[0][1] - 1.0).abs() < 1e-10);
        assert_eq!(dmat[0][1], dmat[1][0]);
        assert!((dmat[0][2] - 1.0).abs() < 1e-10);
        assert!((dmat[1][2] - std::f64::consts::SQRT_2).abs() < 1e-10);
    }

    #[test]
    fn test_metadata() {
        let mut mol = water();
        mol.energy = Some(-76.123);
        mol.comment = Some("test comment".to_string());
        mol.file_name = Some("water.xyz".to_string());
        mol.frame_number = Some(0);
        mol.metadata.insert("time".to_string(), 0.5);
        assert_eq!(mol.energy, Some(-76.123));
        assert_eq!(mol.comment.as_deref(), Some("test comment"));
        assert_eq!(mol.metadata["time"], 0.5);
    }
}
