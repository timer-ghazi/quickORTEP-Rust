use std::io::{BufRead, BufReader};
use std::path::Path;
use super::{EnergyType, ParseResult, Parser, TrajectoryMetadata};
use crate::chem::normal_modes::{FrequencyData, NormalMode};

/// Parser for ORCA .out output files.
pub struct OrcaParser;

/// Check if a file is an ORCA output by looking for the "O   R   C   A" banner
/// in the first 50 lines.
pub fn is_orca_output(path: &Path) -> bool {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let reader = BufReader::new(file);
    for (i, line) in reader.lines().enumerate() {
        if i >= 50 {
            break;
        }
        if let Ok(text) = line {
            if text.contains("O   R   C   A") {
                return true;
            }
        }
    }
    false
}

/// Parse a CARTESIAN COORDINATES (ANGSTROEM) block.
///
/// The block starts with the header line, followed by a "---" separator,
/// then atom lines `symbol x y z`, ending at a blank line.
fn parse_coord_block(lines: &[&str], start: usize) -> (Vec<(String, f64, f64, f64)>, usize) {
    let mut atoms = Vec::new();
    let mut i = start;
    while i < lines.len() {
        let line = lines[i].trim();
        // Blank line terminates the block
        if line.is_empty() {
            break;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() >= 4 {
            // First token is element symbol, then x, y, z
            let symbol = tokens[0].to_string();
            if let (Ok(x), Ok(y), Ok(z)) = (
                tokens[1].parse::<f64>(),
                tokens[2].parse::<f64>(),
                tokens[3].parse::<f64>(),
            ) {
                atoms.push((symbol, x, y, z));
            }
        }
        i += 1;
    }
    (atoms, i)
}

/// Determine which trajectory frame a frequency section belongs to based on
/// its line position relative to optimization cycle markers.
fn determine_freq_frame(
    freq_line: usize,
    cycle_positions: &[(usize, usize)], // (cycle_number, line_index)
    num_frames: usize,
) -> usize {
    if num_frames == 0 {
        return 0;
    }
    if cycle_positions.is_empty() {
        // No optimization cycles → assign to last frame
        return num_frames - 1;
    }

    // If frequency comes before the first cycle, assign to frame 0
    let min_cycle_line = cycle_positions.iter().map(|&(_, li)| li).min().unwrap();
    if freq_line < min_cycle_line {
        return 0;
    }

    // Find the cycle with the largest line_index that is still < freq_line
    let mut best_cycle: usize = 0;
    let mut best_line: usize = 0;
    for &(cycle_num, line_idx) in cycle_positions {
        if line_idx < freq_line && line_idx >= best_line {
            best_cycle = cycle_num;
            best_line = line_idx;
        }
    }

    // Convert 1-based cycle number to 0-based frame index
    let frame = if best_cycle > 0 { best_cycle - 1 } else { 0 };

    // Clamp to valid range
    frame.min(num_frames - 1)
}

/// Check if a line is a mode column header: at least 3 space-separated integers
/// with nothing else on the line.
fn is_mode_header(line: &str) -> bool {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 3 {
        return false;
    }
    tokens.iter().all(|t| t.parse::<usize>().is_ok())
}

/// Parse a single VIBRATIONAL FREQUENCIES section starting at `start`.
///
/// Returns `Some(FrequencyData)` with non-zero-frequency modes, or `None`.
#[allow(clippy::needless_range_loop)]
fn parse_orca_frequency_section(
    lines: &[&str],
    start: usize,
    n_atoms: usize,
) -> Option<FrequencyData> {
    // Phase 1: find section end
    let mut section_end = lines.len();
    for j in (start + 1)..lines.len() {
        if lines[j].contains("VIBRATIONAL FREQUENCIES") {
            section_end = j;
            break;
        }
        if j > start + 100 {
            let l = lines[j];
            if l.contains("GEOMETRY OPTIMIZATION CYCLE")
                || l.contains("FINAL SINGLE POINT ENERGY")
                || l.contains("SUCCESS")
            {
                section_end = j;
                break;
            }
        }
    }

    // Phase 2: parse frequency values
    let mut frequencies: Vec<f64> = Vec::new();
    let mut i = start + 1;
    while i < section_end {
        let line = lines[i].trim();
        if line.starts_with("NORMAL MODES") || line == "NORMAL MODES" {
            break;
        }
        if line.contains(':') && line.contains("cm**-1") {
            if let Some(after_colon) = line.split(':').nth(1) {
                let cleaned = after_colon.replace("cm**-1", "");
                if let Some(first_tok) = cleaned.split_whitespace().next() {
                    if let Ok(val) = first_tok.parse::<f64>() {
                        frequencies.push(val);
                    }
                }
            }
        }
        i += 1;
    }

    // Phase 3: find NORMAL MODES section and parse displacement blocks
    let mut modes_start: Option<usize> = None;
    for j in start..section_end {
        let trimmed = lines[j].trim();
        if trimmed == "NORMAL MODES" || trimmed.starts_with("NORMAL MODES") {
            modes_start = Some(j);
            break;
        }
    }

    // Initialize displacement storage: one Vec<(f64,f64,f64)> per frequency index
    let n_coords = 3 * n_atoms;
    let total_modes = frequencies.len();
    let mut all_displacements: Vec<Vec<(f64, f64, f64)>> =
        vec![vec![(0.0, 0.0, 0.0); n_atoms]; total_modes];

    if let Some(ms) = modes_start {
        i = ms + 1;
        // Skip description lines until first mode header
        while i < section_end {
            if is_mode_header(lines[i]) {
                break;
            }
            i += 1;
        }

        // Parse mode blocks
        while i < section_end {
            if !is_mode_header(lines[i]) {
                i += 1;
                continue;
            }
            let mode_indices: Vec<usize> = lines[i]
                .split_whitespace()
                .filter_map(|t| t.parse::<usize>().ok())
                .collect();
            let n_modes_in_block = mode_indices.len();
            i += 1;

            let mut coord_count = 0;
            while i < section_end && coord_count < n_coords {
                let dline = lines[i].trim();
                if dline.is_empty() || is_mode_header(lines[i]) {
                    break;
                }
                let parts: Vec<&str> = dline.split_whitespace().collect();
                if parts.len() > n_modes_in_block {
                    if let Ok(coord_idx) = parts[0].parse::<usize>() {
                        let atom_idx = coord_idx / 3;
                        let component = coord_idx % 3;
                        if atom_idx < n_atoms {
                            for (mi, &mode_num) in mode_indices.iter().enumerate() {
                                if mi + 1 < parts.len() && mode_num < total_modes {
                                    if let Ok(val) = parts[mi + 1].parse::<f64>() {
                                        let entry = &mut all_displacements[mode_num][atom_idx];
                                        match component {
                                            0 => entry.0 = val,
                                            1 => entry.1 = val,
                                            2 => entry.2 = val,
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }
                        coord_count += 1;
                    }
                }
                i += 1;
            }
        }
    }

    // Phase 4: build FrequencyData, skipping zero-frequency modes
    let mut fd = FrequencyData::new();
    for (idx, &freq) in frequencies.iter().enumerate() {
        if freq.abs() < 0.01 {
            continue;
        }
        let displacements = if idx < all_displacements.len() {
            all_displacements[idx].clone()
        } else {
            vec![(0.0, 0.0, 0.0); n_atoms]
        };
        fd.modes.push(NormalMode {
            frequency: freq,
            reduced_mass: 1.0,
            force_constant: 0.0,
            ir_intensity: 0.0,
            displacements,
        });
    }

    if fd.modes.is_empty() {
        None
    } else {
        Some(fd)
    }
}

impl Parser for OrcaParser {
    fn parse(&self, file_path: &Path) -> Result<ParseResult, String> {
        let content = std::fs::read_to_string(file_path)
            .map_err(|e| format!("Failed to read file: {}", e))?;

        let lines: Vec<&str> = content.lines().collect();
        let mut geometries: Vec<Vec<(String, f64, f64, f64)>> = Vec::new();
        let mut energies: Vec<(usize, f64)> = Vec::new();
        let mut cycle_positions: Vec<(usize, usize)> = Vec::new();
        let mut freq_section_starts: Vec<usize> = Vec::new();
        let mut current_cycle: usize = 0;
        let mut i = 0;

        while i < lines.len() {
            let trimmed = lines[i].trim();

            // Detect coordinate blocks
            if trimmed == "CARTESIAN COORDINATES (ANGSTROEM)" {
                // Skip the separator line "---..."
                let data_start = i + 2;
                if data_start < lines.len() {
                    let (atoms, end) = parse_coord_block(&lines, data_start);
                    if !atoms.is_empty() {
                        geometries.push(atoms);
                    }
                    i = end;
                    continue;
                }
            }

            // Detect final single point energy — associate with current cycle
            if trimmed.starts_with("FINAL SINGLE POINT ENERGY") {
                if let Some(val_str) = trimmed.split_whitespace().last() {
                    if let Ok(energy) = val_str.parse::<f64>() {
                        energies.push((current_cycle, energy));
                    }
                }
            }

            // Detect geometry optimization cycle markers
            if trimmed.contains("GEOMETRY OPTIMIZATION CYCLE") {
                if let Some(last_tok) = trimmed.split_whitespace().last() {
                    if let Ok(cycle_num) = last_tok.parse::<usize>() {
                        cycle_positions.push((cycle_num, i));
                        current_cycle = cycle_num;
                    }
                }
            }

            // Detect vibrational frequency sections
            if trimmed.contains("VIBRATIONAL FREQUENCIES")
                && !trimmed.starts_with('#')
            {
                freq_section_starts.push(i);
            }

            i += 1;
        }

        if geometries.is_empty() {
            return Err("No geometry blocks found in ORCA output".to_string());
        }

        // Check for optimization convergence
        let converged = lines.iter().any(|l| {
            let t = l.trim();
            t.contains("THE OPTIMIZATION HAS CONVERGED")
                || t.contains("HURRAY")
        });

        let mut metadata = TrajectoryMetadata::new("orca");
        metadata.extra.insert("converged".to_string(), converged.to_string());
        let mut raw_frames = Vec::with_capacity(geometries.len());

        for (frame_idx, atoms) in geometries.iter().enumerate() {
            let atom_count = atoms.len();

            let energy = if !cycle_positions.is_empty() {
                // Optimization: look up energy by cycle number (1-based)
                let cycle_num = frame_idx + 1;
                energies.iter().rev()
                    .find(|(c, _)| *c == cycle_num)
                    .map(|(_, e)| *e)
            } else {
                // Single-point or no cycles: use sequential index
                energies.get(frame_idx).map(|(_, e)| *e)
            };

            let comment = match energy {
                Some(e) => format!("Energy= {:.10}", e),
                None => format!("Frame {}", frame_idx + 1),
            };

            metadata.energies.push(energy);
            metadata.energy_types.push(energy.map(|_| EnergyType::Scf));
            metadata.comments.push(comment.clone());

            let mut frame_lines = Vec::with_capacity(atom_count + 2);
            frame_lines.push(atom_count.to_string());
            frame_lines.push(comment);
            for (sym, x, y, z) in atoms {
                frame_lines.push(format!("{}  {:.6}  {:.6}  {:.6}", sym, x, y, z));
            }

            raw_frames.push(frame_lines.join("\n"));
        }

        // Parse frequency sections and associate with frames
        let n_atoms = geometries.first().map(|g| g.len()).unwrap_or(0);
        for &freq_start in &freq_section_starts {
            let frame = determine_freq_frame(freq_start, &cycle_positions, raw_frames.len());
            if let Some(fd) = parse_orca_frequency_section(&lines, freq_start, n_atoms) {
                metadata.freq_data.insert(frame, fd);
            }
        }

        Ok(ParseResult {
            raw_frames,
            metadata,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_data_path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test_data").join(name)
    }

    #[test]
    fn test_is_orca_output_true() {
        let path = test_data_path("TSalA_min-HS--O-DLPNO-CCSD_T-QZVPPD.out");
        assert!(is_orca_output(&path));
    }

    #[test]
    fn test_is_orca_output_false() {
        let path = test_data_path("b3lyp-MeOON.log");
        assert!(!is_orca_output(&path));
    }

    #[test]
    fn test_orca_single_frame() {
        let result = OrcaParser.parse(&test_data_path("TSalA_min-HS--O-DLPNO-CCSD_T-QZVPPD.out")).unwrap();
        assert_eq!(result.raw_frames.len(), 1);
        assert_eq!(result.metadata.format, "orca");
        println!("Frames: {}", result.raw_frames.len());
    }

    #[test]
    fn test_orca_atom_count() {
        let result = OrcaParser.parse(&test_data_path("TSalA_min-HS--O-DLPNO-CCSD_T-QZVPPD.out")).unwrap();
        let frame = &result.raw_frames[0];
        let lines: Vec<&str> = frame.lines().collect();
        let atom_count: usize = lines[0].parse().unwrap();
        assert_eq!(atom_count, 15, "Expected 15 atoms");
        // atom_count + comment + 15 atoms = 17
        assert_eq!(lines.len(), 17);
        println!("Atoms: {}", atom_count);
    }

    #[test]
    fn test_orca_energy() {
        let result = OrcaParser.parse(&test_data_path("TSalA_min-HS--O-DLPNO-CCSD_T-QZVPPD.out")).unwrap();
        let energy = result.metadata.energies[0].expect("Should have energy");
        assert!((energy - (-817.459912032022)).abs() < 1e-6,
            "Energy should be ~-817.459912, got {}", energy);
        println!("Energy: {:.10}", energy);
    }

    #[test]
    fn test_orca_frequency_parsing() {
        let result = OrcaParser.parse(&test_data_path("orca_freq.out")).unwrap();
        assert_eq!(result.raw_frames.len(), 1);
        assert!(!result.metadata.freq_data.is_empty(), "Should have frequency data");
        let freq = result.metadata.freq_data.get(&0).expect("Freq data should be on frame 0");
        assert_eq!(freq.mode_count(), 3, "Expected 3 real modes, got {}", freq.mode_count());
        assert!((freq.modes[0].frequency - 1648.50).abs() < 0.1);
        assert!((freq.modes[1].frequency - 3832.17).abs() < 0.1);
        assert!((freq.modes[2].frequency - 3942.53).abs() < 0.1);
        assert_eq!(freq.modes[0].displacements.len(), 3);
    }

    #[test]
    fn test_determine_freq_frame_no_cycles() {
        let frame = determine_freq_frame(100, &[], 5);
        assert_eq!(frame, 4);
    }

    #[test]
    fn test_determine_freq_frame_before_first_cycle() {
        let cycles = vec![(1, 50), (2, 100)];
        let frame = determine_freq_frame(10, &cycles, 3);
        assert_eq!(frame, 0);
    }

    #[test]
    fn test_determine_freq_frame_after_cycle() {
        let cycles = vec![(1, 50), (2, 100), (3, 150)];
        let frame = determine_freq_frame(120, &cycles, 3);
        assert_eq!(frame, 1);
    }

    #[test]
    fn test_orca_convergence_info() {
        let result = OrcaParser.parse(&test_data_path("TSalA_min-HS--O-DLPNO-CCSD_T-QZVPPD.out")).unwrap();
        let converged = result.metadata.extra.get("converged");
        assert!(converged.is_some(), "Should have converged flag");
    }
}
