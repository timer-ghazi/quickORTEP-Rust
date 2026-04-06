use std::io::{BufRead, BufReader};
use std::path::Path;
use super::{EnergyType, ParseResult, Parser, TrajectoryMetadata};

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

impl Parser for OrcaParser {
    fn parse(&self, file_path: &Path) -> Result<ParseResult, String> {
        let content = std::fs::read_to_string(file_path)
            .map_err(|e| format!("Failed to read file: {}", e))?;

        let lines: Vec<&str> = content.lines().collect();
        let mut geometries: Vec<Vec<(String, f64, f64, f64)>> = Vec::new();
        let mut energies: Vec<f64> = Vec::new();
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

            // Detect final single point energy
            if trimmed.starts_with("FINAL SINGLE POINT ENERGY") {
                // Format: "FINAL SINGLE POINT ENERGY      -817.459912032022"
                if let Some(val_str) = trimmed.split_whitespace().last() {
                    if let Ok(energy) = val_str.parse::<f64>() {
                        energies.push(energy);
                    }
                }
            }

            i += 1;
        }

        if geometries.is_empty() {
            return Err("No geometry blocks found in ORCA output".to_string());
        }

        let mut metadata = TrajectoryMetadata::new("orca");
        let mut raw_frames = Vec::with_capacity(geometries.len());

        for (frame_idx, atoms) in geometries.iter().enumerate() {
            let atom_count = atoms.len();

            let energy = if frame_idx < energies.len() {
                Some(energies[frame_idx])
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
}
