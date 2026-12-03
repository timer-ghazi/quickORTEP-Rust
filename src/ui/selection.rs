use crate::render::zobjects::ZObject;

#[derive(Debug, Clone, PartialEq)]
pub enum HitResult {
    Atom(usize),
    Bond(usize, usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SelectMode {
    Replace,
    Toggle,
}

#[derive(Debug, Clone, Default)]
pub struct SelectionState {
    pub selected_atoms: Vec<usize>,
    pub selected_bonds: Vec<(usize, usize)>,
}

impl SelectionState {
    pub fn new() -> Self { Self::default() }

    pub fn clear(&mut self) {
        self.selected_atoms.clear();
        self.selected_bonds.clear();
    }

    pub fn is_atom_selected(&self, index: usize) -> bool {
        self.selected_atoms.contains(&index)
    }

    pub fn is_bond_selected(&self, a1: usize, a2: usize) -> bool {
        self.selected_bonds.contains(&(a1, a2)) || self.selected_bonds.contains(&(a2, a1))
    }

    pub fn apply_hit(&mut self, hit: HitResult, mode: SelectMode) {
        match mode {
            SelectMode::Replace => {
                self.clear();
                match hit {
                    HitResult::Atom(idx) => self.selected_atoms.push(idx),
                    HitResult::Bond(a1, a2) => self.selected_bonds.push((a1, a2)),
                }
            }
            SelectMode::Toggle => match hit {
                HitResult::Atom(idx) => {
                    if let Some(pos) = self.selected_atoms.iter().position(|&i| i == idx) {
                        self.selected_atoms.remove(pos);
                    } else {
                        self.selected_atoms.push(idx);
                    }
                }
                HitResult::Bond(a1, a2) => {
                    let pos = self.selected_bonds.iter().position(|&(x, y)| {
                        (x == a1 && y == a2) || (x == a2 && y == a1)
                    });
                    if let Some(pos) = pos {
                        self.selected_bonds.remove(pos);
                    } else {
                        self.selected_bonds.push((a1, a2));
                    }
                }
            },
        }
    }

    pub fn atom_count(&self) -> usize { self.selected_atoms.len() }
    pub fn bond_count(&self) -> usize { self.selected_bonds.len() }
}

/// Returns the topmost object at the given screen coordinates.
/// Invisible atoms are never present in `zobjects` (the renderer skips them),
/// so they are naturally excluded from hit-testing.
pub fn hit_test(x: f64, y: f64, zobjects: &[ZObject], bond_tolerance: f64) -> Option<HitResult> {
    for obj in zobjects.iter().rev() {
        match obj {
            ZObject::Atom { cx, cy, radius, atom_index, .. } => {
                let dx = x - cx;
                let dy = y - cy;
                if dx * dx + dy * dy <= radius * radius {
                    return Some(HitResult::Atom(*atom_index));
                }
            }
            // a normal-mode arrow belongs to no bond
            ZObject::Segment { bond_id, .. } if *bond_id == crate::render::zobjects::ARROW_SHAFT => {}
            ZObject::Segment { x1, y1, x2, y2, thickness, bond_id, .. } => {
                let dist = point_to_segment_distance(x, y, *x1, *y1, *x2, *y2);
                if dist <= thickness / 2.0 + bond_tolerance {
                    return Some(HitResult::Bond(bond_id.0, bond_id.1));
                }
            }
            _ => {}
        }
    }
    None
}

fn point_to_segment_distance(px: f64, py: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 0.001 {
        return ((px - x1).powi(2) + (py - y1).powi(2)).sqrt();
    }
    let t = ((px - x1) * dx + (py - y1) * dy) / len_sq;
    let t = t.clamp(0.0, 1.0);
    let proj_x = x1 + t * dx;
    let proj_y = y1 + t * dy;
    ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::color::Color;

    fn make_atom(cx: f64, cy: f64, radius: f64, z: f64, index: usize) -> ZObject {
        ZObject::Atom {
            cx, cy, radius, z, color: Color::WHITE, border_color: Color::WHITE,
            atom_index: index, covalent_radius_screen: radius, label: None, dimmed: false,
        }
    }

    fn make_segment(x1: f64, y1: f64, x2: f64, y2: f64, z: f64, bond_id: (usize, usize)) -> ZObject {
        ZObject::Segment { x1, y1, x2, y2, z, thickness: 4.0, color: Color::WHITE, bond_id, dimmed: false }
    }

    #[test]
    fn an_arrow_shaft_is_not_a_bond() {
        // normal-mode arrows are drawn as segments with no bond of their own
        let objects = vec![make_segment(0.0, 0.0, 100.0, 0.0, 0.0, crate::render::zobjects::ARROW_SHAFT)];
        assert_eq!(hit_test(50.0, 0.0, &objects, 2.0), None);
    }

    #[test]
    fn test_hit_test_atom() {
        let objects = vec![make_atom(100.0, 100.0, 20.0, 0.0, 0)];
        assert_eq!(hit_test(105.0, 105.0, &objects, 2.0), Some(HitResult::Atom(0)));
    }

    #[test]
    fn test_hit_test_miss() {
        let objects = vec![make_atom(100.0, 100.0, 20.0, 0.0, 0)];
        assert_eq!(hit_test(200.0, 200.0, &objects, 2.0), None);
    }

    #[test]
    fn test_hit_test_front_atom_wins() {
        let objects = vec![
            make_atom(100.0, 100.0, 20.0, -5.0, 0),
            make_atom(100.0, 100.0, 20.0, 5.0, 1),
        ];
        assert_eq!(hit_test(100.0, 100.0, &objects, 2.0), Some(HitResult::Atom(1)));
    }

    #[test]
    fn test_hit_test_bond() {
        let objects = vec![make_segment(50.0, 100.0, 150.0, 100.0, 0.0, (0, 1))];
        assert_eq!(hit_test(100.0, 101.0, &objects, 2.0), Some(HitResult::Bond(0, 1)));
    }

    #[test]
    fn test_selection_replace() {
        let mut sel = SelectionState::new();
        sel.apply_hit(HitResult::Atom(0), SelectMode::Replace);
        assert_eq!(sel.selected_atoms, vec![0]);
        sel.apply_hit(HitResult::Atom(1), SelectMode::Replace);
        assert_eq!(sel.selected_atoms, vec![1]);
    }

    #[test]
    fn test_selection_toggle() {
        let mut sel = SelectionState::new();
        sel.apply_hit(HitResult::Atom(0), SelectMode::Toggle);
        sel.apply_hit(HitResult::Atom(1), SelectMode::Toggle);
        assert_eq!(sel.selected_atoms, vec![0, 1]);
        sel.apply_hit(HitResult::Atom(0), SelectMode::Toggle);
        assert_eq!(sel.selected_atoms, vec![1]);
    }

    #[test]
    fn test_selection_clear() {
        let mut sel = SelectionState::new();
        sel.apply_hit(HitResult::Atom(0), SelectMode::Replace);
        sel.apply_hit(HitResult::Bond(1, 2), SelectMode::Toggle);
        sel.clear();
        assert!(sel.selected_atoms.is_empty());
        assert!(sel.selected_bonds.is_empty());
    }

    #[test]
    fn test_is_selected() {
        let mut sel = SelectionState::new();
        sel.apply_hit(HitResult::Atom(3), SelectMode::Replace);
        assert!(sel.is_atom_selected(3));
        assert!(!sel.is_atom_selected(0));
    }

    #[test]
    fn test_bond_selection_symmetric() {
        let mut sel = SelectionState::new();
        sel.apply_hit(HitResult::Bond(0, 1), SelectMode::Replace);
        assert!(sel.is_bond_selected(0, 1));
        assert!(sel.is_bond_selected(1, 0));
    }

    #[test]
    fn test_point_to_segment() {
        let d = point_to_segment_distance(50.0, 10.0, 0.0, 0.0, 100.0, 0.0);
        assert!((d - 10.0).abs() < 0.01);
    }
}
