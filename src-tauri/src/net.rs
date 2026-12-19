//! One HTTPS agent for symbol downloads and update checks.
//! Uses the Windows TLS stack (schannel) and always has timeouts, so a slow
//! network at sign-in can never hang the startup apply.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use ureq::native_tls::TlsConnector;

pub fn agent(read_timeout: Duration) -> Result<ureq::Agent, String> {
    let tls = TlsConnector::new().map_err(|e| format!("Could not start TLS: {e}"))?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(tls))
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(read_timeout)
        .user_agent(concat!("windows-insider-watermark-remover/", env!("CARGO_PKG_VERSION")))
        .build())
}

/// GET a URL into memory. `Ok(None)` on HTTP 404.
pub fn get_bytes(url: &str, read_timeout: Duration, max_len: u64) -> Result<Option<Vec<u8>>, String> {
    let resp = match agent(read_timeout)?.get(url).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(ureq::Error::Status(code, _)) => return Err(format!("Server answered HTTP {code}.")),
        Err(e) => return Err(format!("Network error: {e}")),
    };
    let hint: usize = resp
        .header("Content-Length")
        .and_then(|h| h.parse().ok())
        .unwrap_or(1 << 20);
    let mut buf = Vec::with_capacity(hint.min(max_len as usize));
    resp.into_reader()
        .take(max_len)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Download interrupted: {e}"))?;
    Ok(Some(buf))
}
