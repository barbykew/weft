//! weft-hook: called by Claude Code hooks inside a Weft pane.
//!
//! Usage (from a pane's generated settings.json):  weft-hook <HookEventName>
//!
//! It forwards the hook's stdin JSON to the Weft hub over localhost and prints
//! whatever the hub answers (for example `additionalContext`) to stdout. It is
//! std-only so it starts in a few milliseconds. If the hub is not reachable, it
//! exits 0 silently so it never blocks Claude.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

fn main() {
    let event = std::env::args().nth(1).unwrap_or_default();
    let (Ok(hub), Ok(token), Ok(pane)) = (
        std::env::var("WEFT_HUB"),
        std::env::var("WEFT_TOKEN"),
        std::env::var("WEFT_PANE"),
    ) else {
        return;
    };
    if event.is_empty() || !event.chars().all(|c| c.is_ascii_alphanumeric()) {
        return;
    }
    let Ok(addr) = hub.parse::<SocketAddr>() else { return };

    let mut body = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut body);

    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(800)) else { return };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let head = format!(
        "POST /hook/{event} HTTP/1.1\r\nHost: {hub}\r\nAuthorization: Bearer {token}\r\nX-Weft-Pane: {pane}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if stream.write_all(head.as_bytes()).is_err() || stream.write_all(&body).is_err() {
        return;
    }

    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp);
    let Some(split) = resp.windows(4).position(|w| w == b"\r\n\r\n") else { return };
    let headers = String::from_utf8_lossy(&resp[..split]).to_ascii_lowercase();
    if !headers.starts_with("http/1.1 200") {
        return;
    }
    let mut payload = &resp[split + 4..];
    // The hub always sends Content-Length, but trim to it defensively.
    if let Some(len) = headers
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse::<usize>().ok())
    {
        payload = &payload[..len.min(payload.len())];
    }
    if !payload.is_empty() {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(payload);
        let _ = out.flush();
    }
}
