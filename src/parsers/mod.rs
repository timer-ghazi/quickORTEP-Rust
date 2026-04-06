pub mod gaussian;
pub mod orca;
pub mod xyz;

use std::collections::HashMap;
use std::path::Path;

/// Energy type classification for priority-based selection.
#[derive(Debug, Clone, PartialEq)]
pub enum EnergyType {
    Scf,
    Mp2,
    DoubleHybrid,
    External,
}

impl EnergyType {
    /// Numeric priority (higher = takes precedence).
    pub fn priority(&self) -> u8 {
        match self {
            EnergyType::Scf => 0,
            EnergyType::Mp2 => 1,
            EnergyType::DoubleHybrid => 2,
            EnergyType::External => 3,
        }
    }
}

/// Metadata extracted during parsing.
#[derive(Debug, Clone)]
pub struct TrajectoryMetadata {
    pub format: String,
    pub energies: Vec<Option<f64>>,
    pub energy_types: Vec<Option<EnergyType>>,
    pub comments: Vec<String>,
    pub extra: HashMap<String, String>,
    pub freq_data: HashMap<usize, crate::chem::normal_modes::FrequencyData>,
}

impl TrajectoryMetadata {
    pub fn new(format: &str) -> Self {
        Self {
            format: format.to_string(),
            energies: Vec::new(),
            energy_types: Vec::new(),
            comments: Vec::new(),
            extra: HashMap::new(),
            freq_data: HashMap::new(),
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
