use std::collections::VecDeque;

/// Check whether the bond between atoms `a` and `b` lies inside a cycle.
///
/// Uses BFS from `a` with the direct a-b edge excluded. If `b` is still
/// reachable, an alternate path exists and the bond is in a cycle.
pub fn bond_is_in_cycle(bond_matrix: &[Vec<f64>], a: usize, b: usize) -> bool {
    let n = bond_matrix.len();
    let mut visited = vec![false; n];
    let mut queue = VecDeque::new();

    visited[a] = true;
    queue.push_back(a);

    while let Some(cur) = queue.pop_front() {
        for neighbor in 0..n {
            if visited[neighbor] {
                continue;
            }
            if bond_matrix[cur][neighbor] <= 0.0 {
                continue;
            }
            // Skip the direct a-b edge (in both directions)
            if (cur == a && neighbor == b) || (cur == b && neighbor == a) {
                continue;
            }
            if neighbor == b {
                return true;
            }
            visited[neighbor] = true;
            queue.push_back(neighbor);
        }
    }

    false
}

/// Split a molecule into two fragments by removing the bond between `a` and `b`.
///
/// Returns `None` if the bond is in a cycle (splitting is ill-defined).
/// Otherwise returns `Some((frag_a, frag_b))` where `frag_a` contains `a`
/// and `frag_b` contains `b`, each being the set of atoms reachable from
/// that endpoint with the bond removed.
pub fn split_fragments_across_bond(
    bond_matrix: &[Vec<f64>],
    a: usize,
    b: usize,
) -> Option<(Vec<usize>, Vec<usize>)> {
    if bond_is_in_cycle(bond_matrix, a, b) {
        return None;
    }

    let frag_a = bfs_fragment(bond_matrix, a, a, b);
    let frag_b = bfs_fragment(bond_matrix, b, a, b);

    Some((frag_a, frag_b))
}

/// BFS from `start`, excluding the direct edge between `exc_a` and `exc_b`.
/// Returns the sorted list of reachable atom indices.
fn bfs_fragment(
    bond_matrix: &[Vec<f64>],
    start: usize,
    exc_a: usize,
    exc_b: usize,
) -> Vec<usize> {
    let n = bond_matrix.len();
    let mut visited = vec![false; n];
    let mut queue = VecDeque::new();
    let mut fragment = Vec::new();

    visited[start] = true;
    queue.push_back(start);
    fragment.push(start);

    while let Some(cur) = queue.pop_front() {
        for neighbor in 0..n {
            if visited[neighbor] {
                continue;
            }
            if bond_matrix[cur][neighbor] <= 0.0 {
                continue;
            }
            // Skip the excluded bond in both directions
            if (cur == exc_a && neighbor == exc_b) || (cur == exc_b && neighbor == exc_a) {
                continue;
            }
            visited[neighbor] = true;
            queue.push_back(neighbor);
            fragment.push(neighbor);
        }
    }

    fragment.sort();
    fragment
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: create an n×n zero bond matrix.
    fn empty_matrix(n: usize) -> Vec<Vec<f64>> {
        vec![vec![0.0; n]; n]
    }

    /// Helper: set a symmetric bond in the matrix.
    fn set_bond(m: &mut [Vec<f64>], a: usize, b: usize) {
        m[a][b] = 1.0;
        m[b][a] = 1.0;
    }

    // --- bond_is_in_cycle tests ---

    #[test]
    fn linear_chain_bond_not_in_cycle() {
        // A(0) - B(1) - C(2)
        let mut m = empty_matrix(3);
        set_bond(&mut m, 0, 1);
        set_bond(&mut m, 1, 2);

        assert!(!bond_is_in_cycle(&m, 0, 1));
        assert!(!bond_is_in_cycle(&m, 1, 2));
    }

    #[test]
    fn triangle_all_bonds_in_cycle() {
        // A(0) - B(1) - C(2) - A(0)
        let mut m = empty_matrix(3);
        set_bond(&mut m, 0, 1);
        set_bond(&mut m, 1, 2);
        set_bond(&mut m, 2, 0);

        assert!(bond_is_in_cycle(&m, 0, 1));
        assert!(bond_is_in_cycle(&m, 1, 2));
        assert!(bond_is_in_cycle(&m, 2, 0));
    }

    #[test]
    fn biphenyl_ring_bonds_in_cycle_bridge_not() {
        // Two triangles: 0-1-2 and 3-4-5, connected by bridge 2-3
        let mut m = empty_matrix(6);
        // First triangle
        set_bond(&mut m, 0, 1);
        set_bond(&mut m, 1, 2);
        set_bond(&mut m, 2, 0);
        // Second triangle
        set_bond(&mut m, 3, 4);
        set_bond(&mut m, 4, 5);
        set_bond(&mut m, 5, 3);
        // Bridge
        set_bond(&mut m, 2, 3);

        // Ring bonds should be in a cycle
        assert!(bond_is_in_cycle(&m, 0, 1));
        assert!(bond_is_in_cycle(&m, 1, 2));
        assert!(bond_is_in_cycle(&m, 2, 0));
        assert!(bond_is_in_cycle(&m, 3, 4));
        assert!(bond_is_in_cycle(&m, 4, 5));
        assert!(bond_is_in_cycle(&m, 5, 3));

        // Bridge should NOT be in a cycle
        assert!(!bond_is_in_cycle(&m, 2, 3));
    }

    // --- split_fragments_across_bond tests ---

    #[test]
    fn split_linear_chain() {
        // A(0) - B(1) - C(2), split across 0-1
        let mut m = empty_matrix(3);
        set_bond(&mut m, 0, 1);
        set_bond(&mut m, 1, 2);

        let (frag_a, frag_b) = split_fragments_across_bond(&m, 0, 1).unwrap();
        assert_eq!(frag_a, vec![0]);
        assert_eq!(frag_b, vec![1, 2]);
    }

    #[test]
    fn split_branched() {
        // 0-1, 1-2, 1-3: split across 0-1
        let mut m = empty_matrix(4);
        set_bond(&mut m, 0, 1);
        set_bond(&mut m, 1, 2);
        set_bond(&mut m, 1, 3);

        let (frag_a, frag_b) = split_fragments_across_bond(&m, 0, 1).unwrap();
        assert_eq!(frag_a, vec![0]);
        assert_eq!(frag_b, vec![1, 2, 3]);
    }

    #[test]
    fn split_cycle_returns_none() {
        // Triangle: bond is in cycle, split should return None
        let mut m = empty_matrix(3);
        set_bond(&mut m, 0, 1);
        set_bond(&mut m, 1, 2);
        set_bond(&mut m, 2, 0);

        assert!(split_fragments_across_bond(&m, 0, 1).is_none());
    }

    #[test]
    fn split_biphenyl_bridge() {
        // Two triangles 0-1-2 and 3-4-5, bridge 2-3
        let mut m = empty_matrix(6);
        set_bond(&mut m, 0, 1);
        set_bond(&mut m, 1, 2);
        set_bond(&mut m, 2, 0);
        set_bond(&mut m, 3, 4);
        set_bond(&mut m, 4, 5);
        set_bond(&mut m, 5, 3);
        set_bond(&mut m, 2, 3);

        let (frag_a, frag_b) = split_fragments_across_bond(&m, 2, 3).unwrap();
        assert_eq!(frag_a, vec![0, 1, 2]);
        assert_eq!(frag_b, vec![3, 4, 5]);
    }
}
