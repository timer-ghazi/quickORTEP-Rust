use std::path::Path;
use super::{ParseResult, Parser, TrajectoryMetadata};

/// Parser for .xyz and .trj files.
pub struct XyzParser;

/// Extract energy from a comment line.
///
/// Recognizes:
/// - "Energy= -76.123" or "E= -76.123" (labeled)
/// - A single floating-point number as the entire comment (unlabeled)
fn parse_energy(comment: &str) -> Option<f64> {
    let trimmed = comment.trim();

    // Try labeled patterns: "Energy= value" or "E= value"
    for prefix in &["Energy=", "energy=", "E=", "e="] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if let Ok(val) = rest.split_whitespace().next()?.parse::<f64>() {
                return Some(val);
            }
        }
    }

    // Try: entire comment is a single float
    if let Ok(val) = trimmed.parse::<f64>() {
        return Some(val);
    }

    None
}

/// Extract metadata key=value pairs from a comment line.
///
/// Recognizes fields like "coord=bohr", "time=0.5" embedded in the comment.
fn parse_metadata_fields(comment: &str) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    for token in comment.split_whitespace() {
        if let Some((key, val)) = token.split_once('=') {
            let key_lower = key.to_lowercase();
            // Skip energy keys — those are handled by parse_energy
            if key_lower != "energy" && key_lower != "e" {
                fields.push((key_lower, val.to_string()));
            }
        }
    }
    fields
}

/// Resolve an atom identifier to an element symbol.
///
/// Accepts element symbols ("C", "He") or atomic numbers ("6", "2").
fn resolve_atom_symbol(token: &str) -> Result<String, String> {
    let trimmed = token.trim();

    // Try parsing as atomic number
    if let Ok(num) = trimmed.parse::<u8>() {
        if let Some(elem) = crate::chem::elements::lookup_by_number(num) {
            return Ok(elem.symbol.to_string());
        }
        return Err(format!("Unknown atomic number: {}", num));
    }

    // Validate as element symbol
    if crate::chem::elements::is_valid(trimmed) {
        // Normalize: "he" -> "He"
        let mut chars = trimmed.chars();
        let first: String = chars.next().unwrap().to_uppercase().collect();
        let rest: String = chars.collect::<String>().to_lowercase();
        return Ok(format!("{}{}", first, rest));
    }

    Err(format!("Unknown atom identifier: '{}'", trimmed))
}

impl Parser for XyzParser {
    fn parse(&self, file_path: &Path) -> Result<ParseResult, String> {
        let content = std::fs::read_to_string(file_path)
            .map_err(|e| format!("Failed to read file: {}", e))?;

        let lines: Vec<&str> = content.lines().collect();
        let mut raw_frames = Vec::new();
        let mut metadata = TrajectoryMetadata::new("xyz");
        let mut pos = 0;

        while pos < lines.len() {
            // Skip blank lines between frames
            if lines[pos].trim().is_empty() {
                pos += 1;
                continue;
            }

            // Line 1: atom count
            let atom_count: usize = lines[pos]
                .trim()
                .parse()
                .map_err(|_| format!("Expected atom count at line {}, got: '{}'", pos + 1, lines[pos]))?;
            pos += 1;

            // Line 2: comment
            if pos >= lines.len() {
                return Err(format!("Unexpected end of file after atom count at line {}", pos));
            }
            let comment = lines[pos].to_string();
            pos += 1;

            // Extract energy from comment
            let energy = parse_energy(&comment);
            metadata.energies.push(energy);
            metadata.energy_types.push(None);
            metadata.comments.push(comment.clone());

            // Lines 3..3+atom_count: atom data
            if pos + atom_count > lines.len() {
                return Err(format!(
                    "Expected {} atoms starting at line {}, but file has only {} lines",
                    atom_count, pos + 1, lines.len()
                ));
            }

            // Build raw XYZ frame text (atom_count + comment + atoms)
            let mut frame_lines = Vec::with_capacity(atom_count + 2);
            frame_lines.push(atom_count.to_string());
            frame_lines.push(comment);

            for i in 0..atom_count {
                let line = lines[pos + i];
                let tokens: Vec<&str> = line.split_whitespace().collect();
                if tokens.len() < 4 {
                    return Err(format!(
                        "Expected 'symbol x y z' at line {}, got: '{}'",
                        pos + i + 1, line
                    ));
                }

                // Validate atom symbol/number
                let symbol = resolve_atom_symbol(tokens[0])?;

                // Validate coordinates
                for (j, coord_name) in ["x", "y", "z"].iter().enumerate() {
                    tokens[j + 1].parse::<f64>().map_err(|_| {
                        format!(
                            "Invalid {} coordinate at line {}: '{}'",
                            coord_name, pos + i + 1, tokens[j + 1]
                        )
                    })?;
                }

                // Rebuild line with normalized symbol
                frame_lines.push(format!(
                    "{}  {}  {}  {}",
                    symbol, tokens[1], tokens[2], tokens[3]
                ));
            }

            raw_frames.push(frame_lines.join("\n"));
            pos += atom_count;
        }

        if raw_frames.is_empty() {
            return Err("No frames found in file".to_string());
        }

        // Check first frame's comment for coordinate unit metadata
        if let Some(first_comment) = metadata.comments.first() {
            let fields = parse_metadata_fields(first_comment);
            for (key, val) in fields {
                metadata.extra.insert(key, val);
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
    fn test_parse_energy_labeled() {
        assert_eq!(parse_energy("Energy= -76.123"), Some(-76.123));
        assert_eq!(parse_energy("E= -76.123"), Some(-76.123));
        assert_eq!(parse_energy("energy= -76.123"), Some(-76.123));
    }

    #[test]
    fn test_parse_energy_unlabeled() {
        assert_eq!(parse_energy("-76.123"), Some(-76.123));
        assert_eq!(parse_energy("42.0"), Some(42.0));
    }

    #[test]
    fn test_parse_energy_none() {
        assert_eq!(parse_energy("Water molecule"), None);
        assert_eq!(parse_energy(""), None);
        assert_eq!(parse_energy("some random text"), None);
    }

    #[test]
    fn test_parse_metadata_fields() {
        let fields = parse_metadata_fields("Energy= -76.0 coord=bohr time=0.5");
        assert!(fields.iter().any(|(k, v)| k == "coord" && v == "bohr"));
        assert!(fields.iter().any(|(k, v)| k == "time" && v == "0.5"));
        assert!(!fields.iter().any(|(k, _)| k == "energy"));
    }

    #[test]
    fn test_resolve_atom_symbol_by_name() {
        assert_eq!(resolve_atom_symbol("C").unwrap(), "C");
        assert_eq!(resolve_atom_symbol("He").unwrap(), "He");
        assert_eq!(resolve_atom_symbol("he").unwrap(), "He");
        assert_eq!(resolve_atom_symbol("FE").unwrap(), "Fe");
    }

    #[test]
    fn test_resolve_atom_symbol_by_number() {
        assert_eq!(resolve_atom_symbol("6").unwrap(), "C");
        assert_eq!(resolve_atom_symbol("1").unwrap(), "H");
        assert_eq!(resolve_atom_symbol("8").unwrap(), "O");
    }

    #[test]
    fn test_resolve_atom_symbol_invalid() {
        assert!(resolve_atom_symbol("Xx").is_err());
        assert!(resolve_atom_symbol("0").is_err());
        assert!(resolve_atom_symbol("200").is_err());
    }

    #[test]
    fn test_parse_water_single_frame() {
        let result = XyzParser.parse(&test_data_path("water.xyz")).unwrap();
        assert_eq!(result.raw_frames.len(), 1);
        assert_eq!(result.metadata.format, "xyz");
        assert_eq!(result.metadata.energies[0], None);
        assert!(result.metadata.comments[0].contains("Water"));

        let frame = &result.raw_frames[0];
        let lines: Vec<&str> = frame.lines().collect();
        assert_eq!(lines[0], "3");
        assert_eq!(lines.len(), 5);
        assert!(lines[2].starts_with("O"));
    }

    #[test]
    fn test_parse_ethanol_with_energy() {
        let result = XyzParser.parse(&test_data_path("ethanol.xyz")).unwrap();
        assert_eq!(result.raw_frames.len(), 1);
        let energy = result.metadata.energies[0].unwrap();
        assert!((energy - (-154.123456)).abs() < 1e-6);
    }

    #[test]
    fn test_parse_trajectory_multi_frame() {
        let result = XyzParser.parse(&test_data_path("trajectory.xyz")).unwrap();
        assert_eq!(result.raw_frames.len(), 3);
        assert_eq!(result.metadata.energies.len(), 3);

        assert!((result.metadata.energies[0].unwrap() - (-76.0)).abs() < 1e-6);
        assert!((result.metadata.energies[1].unwrap() - (-76.05)).abs() < 1e-6);
        assert!((result.metadata.energies[2].unwrap() - (-76.04)).abs() < 1e-6);

        for frame in &result.raw_frames {
            let lines: Vec<&str> = frame.lines().collect();
            assert_eq!(lines[0], "3");
            assert_eq!(lines.len(), 5);
        }
    }

    #[test]
    fn test_parse_nonexistent_file() {
        let result = XyzParser.parse(Path::new("nonexistent.xyz"));
        assert!(result.is_err());
    }
}
