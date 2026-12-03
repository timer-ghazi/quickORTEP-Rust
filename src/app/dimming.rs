//! Dimming in the viewer, keys `z` and `Z` (drawing: see `render::dim`).
//!
//! `z` dims every atom outside the selection; pressed again with the same
//! selection, or with nothing selected, it undims everything. `Z` dims the
//! selected atoms, adding to those already dimmed. Neither changes the
//! selection (graphs and bond edits use it).

use std::collections::BTreeSet;

use super::AppState;

/// Which atoms are dimmed, by 0-based number. Kept across frames, the
/// hydrogen toggle, and a reload that leaves the atoms the same.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Dimming {
    /// `z`: the atoms kept bright. Every other atom is dimmed, including atoms
    /// that only some frames have. `None`: no focus.
    pub focus: Option<BTreeSet<usize>>,
    /// `Z`: atoms dimmed as well.
    pub dimmed: BTreeSet<usize>,
}

impl Dimming {
    pub fn is_active(&self) -> bool {
        self.focus.is_some() || !self.dimmed.is_empty()
    }

    pub fn is_dimmed(&self, atom: usize) -> bool {
        self.focus.as_ref().is_some_and(|keep| !keep.contains(&atom)) || self.dimmed.contains(&atom)
    }
}

fn atoms(n: usize) -> String {
    if n == 1 { "1 atom".to_string() } else { format!("{} atoms", n) }
}

impl AppState {
    /// Mark the snapshot's dimmed atoms.
    pub(crate) fn apply_dimming(&mut self) {
        for (i, atom) in self.snapshot.atoms.iter_mut().enumerate() {
            atom.dimmed = self.dimming.is_dimmed(i);
        }
    }

    /// Drawn atoms that are dimmed (hidden hydrogens are not counted).
    pub fn dimmed_drawn_count(&self) -> usize {
        self.snapshot.atoms.iter().filter(|a| a.visible && a.dimmed).count()
    }

    /// The selected atoms, with both atoms of every selected bond (0-based);
    /// numbers the molecule does not have are left out.
    pub(crate) fn selected_atom_set(&self) -> BTreeSet<usize> {
        let n = self.snapshot.atoms.len();
        self.selection
            .selected_atoms
            .iter()
            .copied()
            .chain(self.selection.selected_bonds.iter().flat_map(|&(i, j)| [i, j]))
            .filter(|&i| i < n)
            .collect()
    }

    /// `z`.
    pub(super) fn focus_selection(&mut self) {
        let keep = self.selected_atom_set();
        let again = self.dimming.focus.as_ref() == Some(&keep) && self.dimming.dimmed.is_empty();
        if keep.is_empty() || again {
            if self.dimming.is_active() {
                self.dimming = Dimming::default();
                self.messages.info("Dimming off");
            } else {
                self.messages.info("Select the atoms to keep bright (click, Shift+click), then press z");
            }
            self.apply_dimming();
        } else {
            self.dimming = Dimming { focus: Some(keep), dimmed: BTreeSet::new() };
            self.apply_dimming();
            let n = self.dimmed_drawn_count();
            self.messages.info(&format!("Dimmed {} outside the selection (z again: undim)", atoms(n)));
        }
        self.needs_redraw = true;
    }

    /// `Z`.
    pub(super) fn dim_selection(&mut self) {
        let picked = self.selected_atom_set();
        if picked.is_empty() {
            self.messages.info("Select the atoms to dim (click, Shift+click), then press Z");
        } else {
            self.dimming.dimmed.extend(picked);
            self.apply_dimming();
            let n = self.dimmed_drawn_count();
            self.messages.info(&format!("Dimmed {} (z with nothing selected: undim)", atoms(n)));
        }
        self.needs_redraw = true;
    }

    /// Before a reload replaces the document: the atom numbers keep their
    /// meaning only if the new atoms are the same elements in the same order.
    pub(super) fn check_dimming_for(&mut self, new_atoms: &[crate::chem::atom::Atom]) {
        let same = new_atoms.iter().map(|a| &a.symbol).eq(self.doc.molecule.atoms.iter().map(|a| &a.symbol));
        if !same && self.dimming.is_active() {
            self.dimming = Dimming::default();
            self.messages.info("Dimming off (the file has other atoms now)");
        }
    }
}
