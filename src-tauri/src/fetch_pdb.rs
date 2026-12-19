use std::time::Duration;

use crate::net;

pub fn build_url(guid: &str) -> String {
    format!("https://msdl.microsoft.com/download/symbols/shell32.pdb/{guid}/shell32.pdb")
}

/// Download a PDB. Returns None on 404 (Insider symbols often lag) or any
/// network failure, so callers fall back to the local scan.
pub fn try_fetch(url: &str) -> Option<Vec<u8>> {
    net::get_bytes(url, Duration::from_secs(30), 200 << 20).ok().flatten()
}
