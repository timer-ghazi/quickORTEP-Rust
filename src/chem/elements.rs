use super::elements_data::ELEMENTS;

/// Core data for one element.
#[derive(Debug, Clone)]
pub struct ElementRecord {
    pub symbol: &'static str,
    pub name: &'static str,
    pub atomic_number: u8,
    pub period: u8,
    pub group: Option<u8>,
    pub classification: &'static str,
    pub mass: f64,
    pub vdw_radius: Option<f64>,
    pub covalent_radii_cordero: CovalentRadii,
    pub covalent_radii_pyykko: CovalentRadii,
    pub electronegativity_pauling: Option<f64>,
    pub electronegativity_allen: Option<f64>,
    pub color_jmol: Option<[u8; 3]>,
    pub color_rasmol: Option<[u8; 3]>,
}

/// Single/double/triple covalent radii in Angstroms.
#[derive(Debug, Clone, Copy)]
pub struct CovalentRadii {
    pub single: Option<f64>,
    pub double: Option<f64>,
    pub triple: Option<f64>,
}

/// Normalize an element symbol: "he" → "He", "FE" → "Fe".
fn normalize_symbol(symbol: &str) -> Option<String> {
    let trimmed = symbol.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut chars = trimmed.chars();
    let first = chars.next()?.to_uppercase().to_string();
    let rest: String = chars.collect::<String>().to_lowercase();
    Some(format!("{}{}", first, rest))
}

/// Look up an element by symbol (case-insensitive).
pub fn lookup(symbol: &str) -> Option<&'static ElementRecord> {
    let normalized = normalize_symbol(symbol)?;
    ELEMENTS.iter().find(|e| e.symbol == normalized)
}

/// Look up an element by atomic number (1-118).
pub fn lookup_by_number(atomic_number: u8) -> Option<&'static ElementRecord> {
    ELEMENTS.iter().find(|e| e.atomic_number == atomic_number)
}

/// Check if a symbol is a valid element.
pub fn is_valid(symbol: &str) -> bool {
    lookup(symbol).is_some()
}

/// Get covalent radius in Angstroms. Defaults to Cordero single-bond.
pub fn covalent_radius(symbol: &str, source: &str, order: &str) -> Option<f64> {
    let elem = lookup(symbol)?;
    let radii = match source {
        "cordero" => &elem.covalent_radii_cordero,
        "pyykko" => &elem.covalent_radii_pyykko,
        _ => return None,
    };
    match order {
        "single" => radii.single,
        "double" => radii.double,
        "triple" => radii.triple,
        _ => None,
    }
}

/// Get element color as RGB tuple. Defaults to Rasmol palette.
pub fn color_rgb(symbol: &str, palette: &str) -> Option<[u8; 3]> {
    let elem = lookup(symbol)?;
    match palette {
        "Jmol" | "jmol" => elem.color_jmol,
        "Rasmol" | "rasmol" => elem.color_rasmol,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lookup_hydrogen() {
        let h = lookup("H").expect("H should exist");
        assert_eq!(h.symbol, "H");
        assert_eq!(h.name, "Hydrogen");
        assert_eq!(h.atomic_number, 1);
        assert_eq!(h.period, 1);
        assert_eq!(h.group, Some(1));
        assert_eq!(h.classification, "nonmetal");
        assert!((h.mass - 1.008).abs() < 0.001);
    }

    #[test]
    fn test_lookup_case_insensitive() {
        assert!(lookup("he").is_some());
        assert!(lookup("HE").is_some());
        assert!(lookup("He").is_some());
        assert_eq!(lookup("he").unwrap().name, "Helium");
    }

    #[test]
    fn test_lookup_invalid() {
        assert!(lookup("Xx").is_none());
        assert!(lookup("").is_none());
        assert!(lookup("foobar").is_none());
    }

    #[test]
    fn test_lookup_by_number() {
        let c = lookup_by_number(6).expect("Carbon should exist");
        assert_eq!(c.symbol, "C");
        assert_eq!(c.name, "Carbon");
    }

    #[test]
    fn test_is_valid() {
        assert!(is_valid("C"));
        assert!(is_valid("fe"));
        assert!(!is_valid("Qq"));
    }

    #[test]
    fn test_vdw_radius() {
        let h = lookup("H").unwrap();
        assert!((h.vdw_radius.unwrap() - 1.2).abs() < 0.01);

        let c = lookup("C").unwrap();
        assert!((c.vdw_radius.unwrap() - 1.7).abs() < 0.01);
    }

    #[test]
    fn test_covalent_radius_cordero() {
        let r = covalent_radius("H", "cordero", "single").unwrap();
        assert!((r - 0.31).abs() < 0.01);
    }

    #[test]
    fn test_covalent_radius_pyykko() {
        let r = covalent_radius("H", "pyykko", "single").unwrap();
        assert!((r - 0.32).abs() < 0.01);
    }

    #[test]
    fn test_covalent_radius_carbon_triple() {
        let r = covalent_radius("C", "pyykko", "triple").unwrap();
        assert!((r - 0.60).abs() < 0.01);
    }

    #[test]
    fn test_electronegativity() {
        let h = lookup("H").unwrap();
        assert!((h.electronegativity_pauling.unwrap() - 2.2).abs() < 0.01);
        assert!((h.electronegativity_allen.unwrap() - 2.3).abs() < 0.01);
    }

    #[test]
    fn test_color_rasmol() {
        let rgb = color_rgb("H", "Rasmol").unwrap();
        assert_eq!(rgb, [255, 255, 255]);
    }

    #[test]
    fn test_color_jmol() {
        let rgb = color_rgb("H", "Jmol").unwrap();
        assert_eq!(rgb, [255, 255, 255]);
    }

    #[test]
    fn test_color_carbon_rasmol() {
        let rgb = color_rgb("C", "Rasmol").unwrap();
        assert_eq!(rgb, [200, 200, 200]);
    }

    #[test]
    fn test_lanthanoid_no_group() {
        let ce = lookup("Ce").unwrap();
        assert_eq!(ce.group, None);
        assert_eq!(ce.classification, "lanthanoid");
    }

    #[test]
    fn test_heavy_element() {
        let og = lookup("Og").unwrap();
        assert_eq!(og.atomic_number, 118);
        assert_eq!(og.name, "Oganesson");
    }
}
