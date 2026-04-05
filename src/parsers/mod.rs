pub mod gaussian;
pub mod orca;
pub mod xyz;

use std::collections::HashMap;
use std::path::Path;

/// Metadata extracted during parsing.
#[derive(Debug, Clone)]
pub struct TrajectoryMetadata {
    /// File format identifier (e.g., "xyz", "gaussian", "orca").
    pub format: String,
    /// Energy per frame (index matches raw_frames index). None if not available.
    pub energies: Vec<Option<f64>>,
    /// Comment line per frame.
    pub comments: Vec<String>,
    /// Additional per-trajectory metadata.
    pub extra: HashMap<String, String>,
    /// Frequency/normal-mode data, if present.
    pub freq_data: Option<crate::chem::normal_modes::FrequencyData>,
}

impl TrajectoryMetadata {
    pub fn new(format: &str) -> Self {
        Self {
            format: format.to_string(),
            energies: Vec::new(),
            comments: Vec::new(),
            extra: HashMap::new(),
            freq_data: None,
        }
    }
}

/// Result of parsing a file: raw XYZ text per frame + metadata.
#[derive(Debug)]
pub struct ParseResult {
    pub raw_frames: Vec<String>,
    pub metadata: TrajectoryMetadata,
}

/// Trait for file format parsers.
pub trait Parser {
    /// Parse a file and return raw frames + metadata.
    fn parse(&self, file_path: &Path) -> Result<ParseResult, String>;
}

/// Detect format from file extension and parse the file.
pub fn load_file(file_path: &str) -> Result<ParseResult, String> {
    let path = Path::new(file_path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "xyz" | "trj" => xyz::XyzParser.parse(path),
        "log" => gaussian::GaussianParser.parse(path),
        "out" => {
            if orca::is_orca_output(path) {
                orca::OrcaParser.parse(path)
            } else {
                gaussian::GaussianParser.parse(path)
            }
        }
        _ => Err(format!("Unsupported file format: .{}", ext)),
    }
}
