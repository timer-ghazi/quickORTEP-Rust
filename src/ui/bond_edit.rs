use crate::render::ortep::BondKind;

#[derive(Debug, Clone)]
pub enum BondEdit {
    Add { atom1: usize, atom2: usize, kind: BondKind },
    Remove { atom1: usize, atom2: usize },
    ChangeType { atom1: usize, atom2: usize, kind: BondKind },
}

#[derive(Debug, Clone, Default)]
pub struct BondEditTracker {
    pub edits: Vec<BondEdit>,
    pub propagate: bool,
}

impl BondEditTracker {
    pub fn new() -> Self { Self::default() }

    pub fn record(&mut self, edit: BondEdit) {
        let (a1, a2) = match &edit {
            BondEdit::Add { atom1, atom2, .. } => (*atom1, *atom2),
            BondEdit::Remove { atom1, atom2 } => (*atom1, *atom2),
            BondEdit::ChangeType { atom1, atom2, .. } => (*atom1, *atom2),
        };
        self.edits.retain(|e| {
            let (ea1, ea2) = match e {
                BondEdit::Add { atom1, atom2, .. } => (*atom1, *atom2),
                BondEdit::Remove { atom1, atom2 } => (*atom1, *atom2),
                BondEdit::ChangeType { atom1, atom2, .. } => (*atom1, *atom2),
            };
            !((ea1 == a1 && ea2 == a2) || (ea1 == a2 && ea2 == a1))
        });
        self.edits.push(edit);
    }

    pub fn clear(&mut self) { self.edits.clear(); }
    pub fn toggle_propagation(&mut self) { self.propagate = !self.propagate; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_record_and_clear() {
        let mut t = BondEditTracker::new();
        t.record(BondEdit::Add { atom1: 0, atom2: 1, kind: BondKind::Covalent });
        assert_eq!(t.edits.len(), 1);
        t.clear();
        assert!(t.edits.is_empty());
    }

    #[test]
    fn test_record_replaces_same_pair() {
        let mut t = BondEditTracker::new();
        t.record(BondEdit::Add { atom1: 0, atom2: 1, kind: BondKind::Covalent });
        t.record(BondEdit::ChangeType { atom1: 0, atom2: 1, kind: BondKind::Nci });
        assert_eq!(t.edits.len(), 1);
    }

    #[test]
    fn test_toggle_propagation() {
        let mut t = BondEditTracker::new();
        assert!(!t.propagate);
        t.toggle_propagation();
        assert!(t.propagate);
    }
}
