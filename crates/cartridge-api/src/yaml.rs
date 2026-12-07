//! YAML output for deployment cartridges.

/// A double-quoted YAML scalar: any text, safely.
pub fn string(text: &str) -> String {
    let mut s = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\t' => s.push_str("\\t"),
            c if (c as u32) < 0x20 => s.push_str(&format!("\\x{:02x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

/// Service cartridges a deployment cartridge can deploy, in order of
/// preference: the first one a profile runs is deployed.
pub const SERVICE_CARTRIDGES: &[&str] = &["rust-axum"];

/// The service cartridge among those a profile runs.
pub fn service_cartridge(cartridges: &[String]) -> Option<&'static str> {
    SERVICE_CARTRIDGES
        .iter()
        .copied()
        .find(|id| cartridges.iter().any(|c| c == id))
}

#[cfg(test)]
mod tests {
    #[test]
    fn strings() {
        assert_eq!(super::string("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }
}
