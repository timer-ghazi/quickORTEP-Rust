use std::path::Path;
use super::{ParseResult, Parser};

pub struct XyzParser;

impl Parser for XyzParser {
    fn parse(&self, _file_path: &Path) -> Result<ParseResult, String> {
        Err("XYZ parser not yet implemented".to_string())
    }
}
