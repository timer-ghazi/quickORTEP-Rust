use super::*;

impl AppState {
    pub(super) fn cycle_selected_bond_type(&mut self) {
        if self.selection.selected_bonds.is_empty() {
            self.messages.info("No bond selected");
            return;
        }
        for &(a1, a2) in &self.selection.selected_bonds {
            if let Some(bond) = self.molecule.bonds.iter_mut().find(|b| {
                (b.atom1 == a1 && b.atom2 == a2) || (b.atom1 == a2 && b.atom2 == a1)
            }) {
                bond.kind = bond.kind.next();
                let kind_name = match bond.kind {
                    crate::render::ortep::BondKind::Covalent => "Covalent",
                    crate::render::ortep::BondKind::Nci => "NCI",
                    crate::render::ortep::BondKind::Ts => "TS",
                    crate::render::ortep::BondKind::Distance => "Distance",
                };
                self.messages.info(&format!("Bond type: {}", kind_name));
                self.bond_edits.record(BondEdit::ChangeType { atom1: a1, atom2: a2, kind: bond.kind });
            }
        }
        self.needs_redraw = true;
    }

    pub(super) fn toggle_bond(&mut self) {
        if self.selection.selected_atoms.len() == 2 {
            let a1 = self.selection.selected_atoms[0];
            let a2 = self.selection.selected_atoms[1];
            let existing = self.molecule.bonds.iter().position(|b| {
                (b.atom1 == a1 && b.atom2 == a2) || (b.atom1 == a2 && b.atom2 == a1)
            });
            if let Some(pos) = existing {
                self.molecule.bonds.remove(pos);
                self.bond_edits.record(BondEdit::Remove { atom1: a1, atom2: a2 });
                self.messages.info("Bond deleted");
            } else {
                self.molecule.bonds.push(crate::render::ortep::Bond {
                    atom1: a1, atom2: a2, kind: crate::render::ortep::BondKind::Covalent,
                });
                self.bond_edits.record(BondEdit::Add {
                    atom1: a1, atom2: a2, kind: crate::render::ortep::BondKind::Covalent,
                });
                self.messages.info("Bond created");
            }
            self.needs_redraw = true;
            return;
        }
        if self.selection.selected_bonds.len() == 1 {
            let (a1, a2) = self.selection.selected_bonds[0];
            self.molecule.bonds.retain(|b| {
                !((b.atom1 == a1 && b.atom2 == a2) || (b.atom1 == a2 && b.atom2 == a1))
            });
            self.bond_edits.record(BondEdit::Remove { atom1: a1, atom2: a2 });
            self.selection.clear();
            self.messages.info("Bond deleted");
            self.needs_redraw = true;
            return;
        }
        self.messages.info("Select 2 atoms or 1 bond to toggle");
    }
}
