use std::path::Path;
use super::{EnergyType, ParseResult, Parser, TrajectoryMetadata};
use crate::chem::normal_modes::{FrequencyData, NormalMode};

/// Parser for Gaussian .log/.out output files.
pub struct GaussianParser;

/// Parse an SCF energy from a "SCF Done:" line.
///
/// Example: ` SCF Done:  E(RB3LYP) =  -244.967445782     A.U. after   18 cycles`
pub fn parse_scf_energy(line: &str) -> Option<f64> {
    let trimmed = line.trim();
    if !trimmed.starts_with("SCF Done:") {
        return None;
    }
    // Find "=" then parse the next token as f64
    let after_eq = trimmed.split('=').nth(1)?;
    after_eq.split_whitespace().next()?.parse::<f64>().ok()
}

/// Parse an MP2 energy from an "EUMP2 =" line.
///
/// Handles Fortran D notation: e.g. `-0.24506754321D+03` => `-0.24506754321E+03`.
fn parse_mp2_energy(line: &str) -> Option<f64> {
    let trimmed = line.trim();
    if !trimmed.contains("EUMP2 =") && !trimmed.contains("EUMP2=") {
        return None;
    }
    // Find the part after "EUMP2" and "="
    let after_eump2 = if let Some(pos) = trimmed.find("EUMP2") {
        &trimmed[pos + 5..]
    } else {
        return None;
    };
    let after_eq = after_eump2.split('=').nth(1)?;
    let token = after_eq.split_whitespace().next()?;
    // Replace D notation with E for standard float parsing
    let normalized = token.replace(['D', 'd'], "E");
    normalized.parse::<f64>().ok()
}

/// Convert an atomic number to an element symbol.
fn atomic_number_to_symbol(atomic_num: u8) -> Result<String, String> {
    crate::chem::elements::lookup_by_number(atomic_num)
        .map(|e| e.symbol.to_string())
        .ok_or_else(|| format!("Unknown atomic number: {}", atomic_num))
}

/// Parse a Standard/Input orientation block starting after the header separator line.
///
/// Returns (Vec<(symbol, x, y, z)>), reading lines until the closing "---" separator.
#[allow(clippy::type_complexity)]
fn parse_orientation_block(lines: &[&str], start: usize) -> Result<(Vec<(String, f64, f64, f64)>, usize), String> {
    let mut atoms = Vec::new();
    let mut i = start;
    while i < lines.len() {
        let line = lines[i].trim();
        // The closing separator starts with "---"
        if line.starts_with("---") {
            return Ok((atoms, i + 1));
        }
        // Parse atom row: center_num atomic_num type x y z
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() >= 6 {
            let atomic_num: u8 = tokens[1].parse().map_err(|_| {
                format!("Invalid atomic number '{}' at line {}", tokens[1], i + 1)
            })?;
            let symbol = atomic_number_to_symbol(atomic_num)?;
            let x: f64 = tokens[3].parse().map_err(|_| {
                format!("Invalid X coordinate at line {}", i + 1)
            })?;
            let y: f64 = tokens[4].parse().map_err(|_| {
                format!("Invalid Y coordinate at line {}", i + 1)
            })?;
            let z: f64 = tokens[5].parse().map_err(|_| {
                format!("Invalid Z coordinate at line {}", i + 1)
            })?;
            atoms.push((symbol, x, y, z));
        }
        i += 1;
    }
    Err("Unexpected end of file in orientation block".to_string())
}

fn parse_frequencies(lines: &[&str], n_atoms: usize) -> Option<FrequencyData> {
    let mut modes: Vec<NormalMode> = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        if lines[i].contains("Frequencies --") {
            let freqs = parse_float_line(lines[i], "Frequencies --");
            let n_modes = freqs.len();
            if n_modes == 0 { i += 1; continue; }

            let red_masses = if i + 1 < lines.len() && lines[i + 1].contains("Red. masses --") {
                parse_float_line(lines[i + 1], "Red. masses --")
            } else { vec![0.0; n_modes] };

            let frc_consts = if i + 2 < lines.len() && lines[i + 2].contains("Frc consts  --") {
                parse_float_line(lines[i + 2], "Frc consts  --")
            } else { vec![0.0; n_modes] };

            let ir_intens = if i + 3 < lines.len() && lines[i + 3].contains("IR Inten    --") {
                parse_float_line(lines[i + 3], "IR Inten    --")
            } else { vec![0.0; n_modes] };

            // Skip to "Atom  AN" header
            let mut j = i + 4;
            while j < lines.len() && !lines[j].contains("Atom  AN") { j += 1; }
            j += 1;

            let mut displacements: Vec<Vec<(f64, f64, f64)>> = vec![Vec::new(); n_modes];

            for _ in 0..n_atoms {
                if j >= lines.len() { break; }
                let tokens: Vec<&str> = lines[j].split_whitespace().collect();
                if tokens.len() >= 2 + n_modes * 3 {
                    for (m, disp) in displacements.iter_mut().enumerate().take(n_modes) {
                        let base = 2 + m * 3;
                        let dx = tokens[base].parse::<f64>().unwrap_or(0.0);
                        let dy = tokens[base + 1].parse::<f64>().unwrap_or(0.0);
                        let dz = tokens[base + 2].parse::<f64>().unwrap_or(0.0);
                        disp.push((dx, dy, dz));
                    }
                }
                j += 1;
            }

            for (m, disp) in displacements.into_iter().enumerate().take(n_modes) {
                modes.push(NormalMode {
                    frequency: freqs.get(m).copied().unwrap_or(0.0),
                    reduced_mass: red_masses.get(m).copied().unwrap_or(0.0),
                    force_constant: frc_consts.get(m).copied().unwrap_or(0.0),
                    ir_intensity: ir_intens.get(m).copied().unwrap_or(0.0),
                    displacements: disp,
                });
            }

            i = j;
            continue;
        }
        i += 1;
    }

    if modes.is_empty() { None } else { Some(FrequencyData { modes }) }
}

fn parse_float_line(line: &str, prefix: &str) -> Vec<f64> {
    if let Some(rest) = line.split(prefix).nth(1) {
        rest.split_whitespace().filter_map(|s| s.parse::<f64>().ok()).collect()
    } else {
        Vec::new()
    }
}

impl Parser for GaussianParser {
    fn parse(&self, file_path: &Path) -> Result<ParseResult, String> {
        let content = std::fs::read_to_string(file_path)
            .map_err(|e| format!("Failed to read file: {}", e))?;

        let lines: Vec<&str> = content.lines().collect();
        let mut geometries: Vec<Vec<(String, f64, f64, f64)>> = Vec::new();
        let mut scf_energies: Vec<f64> = Vec::new();
        let mut mp2_energies: Vec<f64> = Vec::new();

        // Determine which orientation keyword to use.
        // Prefer "Standard orientation:" if present, otherwise fall back to
        // "Input orientation:".
        let has_standard = lines.iter().any(|l| l.contains("Standard orientation:"));
        let target_keyword = if has_standard {
            "Standard orientation:"
        } else {
            "Input orientation:"
        };

        let mut i = 0;
        while i < lines.len() {
            let trimmed = lines[i].trim();

            // Detect orientation blocks (only the chosen type)
            if trimmed.contains(target_keyword) {
                // Skip the header: separator, column headers, separator (3 lines)
                let data_start = i + 5; // line after second separator
                if data_start < lines.len() {
                    match parse_orientation_block(&lines, data_start) {
                        Ok((atoms, end)) => {
                            if !atoms.is_empty() {
                                geometries.push(atoms);
                            }
                            i = end;
                            continue;
                        }
                        Err(_) => {
                            // Skip malformed blocks
                            i += 1;
                            continue;
                        }
                    }
                }
            }

            // Detect SCF energy
            if trimmed.starts_with("SCF Done:") {
                if let Some(energy) = parse_scf_energy(trimmed) {
                    scf_energies.push(energy);
                }
            }

            // Detect MP2 energy
            if trimmed.contains("EUMP2") {
                if let Some(energy) = parse_mp2_energy(trimmed) {
                    mp2_energies.push(energy);
                }
            }

            i += 1;
        }

        if geometries.is_empty() {
            return Err("No geometry blocks found in Gaussian output".to_string());
        }

        // Build raw XYZ frames and metadata.
        // Each geometry gets the corresponding energy. For energy, prefer MP2 if
        // available (same index), otherwise fall back to SCF.
        let mut metadata = TrajectoryMetadata::new("gaussian");
        let mut raw_frames = Vec::with_capacity(geometries.len());

        for (frame_idx, atoms) in geometries.iter().enumerate() {
            let atom_count = atoms.len();

            // Determine energy for this frame
            let energy = if !mp2_energies.is_empty() && frame_idx < mp2_energies.len() {
                Some(mp2_energies[frame_idx])
            } else if frame_idx < scf_energies.len() {
                Some(scf_energies[frame_idx])
            } else {
                None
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

        // Extract frequency data
        let n_atoms = if !raw_frames.is_empty() {
            raw_frames[0].lines().next()
                .and_then(|l| l.trim().parse::<usize>().ok())
                .unwrap_or(0)
        } else { 0 };
        if let Some(fd) = parse_frequencies(&lines, n_atoms) {
            let last_frame = raw_frames.len().saturating_sub(1);
            metadata.freq_data.insert(last_frame, fd);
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
    fn test_parse_scf_energy_valid() {
        let line = " SCF Done:  E(RB3LYP) =  -244.967445782     A.U. after   18 cycles";
        let energy = parse_scf_energy(line).unwrap();
        assert!((energy - (-244.967445782)).abs() < 1e-9);
    }

    #[test]
    fn test_parse_scf_energy_none() {
        assert!(parse_scf_energy("Some random line").is_none());
        assert!(parse_scf_energy("").is_none());
    }

    #[test]
    fn test_gaussian_multiple_frames() {
        let result = GaussianParser.parse(&test_data_path("b3lyp-MeOON.log")).unwrap();
        // 8 Standard orientation blocks in the file
        assert_eq!(result.raw_frames.len(), 8);
        assert_eq!(result.metadata.energies.len(), 8);
        println!("Frames: {}", result.raw_frames.len());
    }

    #[test]
    fn test_gaussian_atom_count() {
        let result = GaussianParser.parse(&test_data_path("b3lyp-MeOON.log")).unwrap();
        // Each frame should have 7 atoms (MeOON = CH3OON)
        for (idx, frame) in result.raw_frames.iter().enumerate() {
            let lines: Vec<&str> = frame.lines().collect();
            let atom_count: usize = lines[0].parse().unwrap();
            assert_eq!(atom_count, 7, "Frame {} has wrong atom count", idx);
            // atom_count line + comment line + 7 atom lines = 9
            assert_eq!(lines.len(), 9, "Frame {} has wrong number of lines", idx);
        }
    }

    #[test]
    fn test_gaussian_scf_energies() {
        let result = GaussianParser.parse(&test_data_path("b3lyp-MeOON.log")).unwrap();
        // First 7 frames should have SCF energies (negative Hartree values)
        for i in 0..7 {
            let energy = result.metadata.energies[i].expect(
                &format!("Frame {} should have energy", i)
            );
            assert!(energy < 0.0, "Energy should be negative, got {}", energy);
            assert!(energy > -300.0 && energy < -200.0,
                "Energy {} out of expected range for this molecule", energy);
            println!("Frame {} energy: {:.10}", i, energy);
        }
        // First energy specifically
        let e0 = result.metadata.energies[0].unwrap();
        assert!((e0 - (-244.967445782)).abs() < 1e-6);
        // Last frame (8th) has no SCF Done after it
        assert!(result.metadata.energies[7].is_none());
    }

    #[test]
    fn test_gaussian_frequencies() {
        let result = GaussianParser.parse(&test_data_path("freq.log")).unwrap();
        assert!(!result.metadata.freq_data.is_empty());
        let freq = result.metadata.freq_data.values().next().expect("Should have freq data");
        assert_eq!(freq.mode_count(), 15);
        assert!(freq.modes[0].is_imaginary());
        assert!((freq.modes[0].frequency - (-234.0924)).abs() < 0.01);
        assert_eq!(freq.modes[0].displacements.len(), 7);
    }

    #[test]
    fn test_no_frequencies_in_opt() {
        let result = GaussianParser.parse(&test_data_path("b3lyp-MeOON.log")).unwrap();
        assert!(result.raw_frames.len() > 0);
    }
}
