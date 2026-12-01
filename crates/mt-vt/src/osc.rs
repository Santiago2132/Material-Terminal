//! OSC parsing helpers: percent-decoding for OSC 7, title sanitization for OSC 0/2,
//! hyperlinks for OSC 8, and notification extraction for OSC 9/777.

/// Percent-decodes UTF-8 bytes from an `OSC 7` `file://` URL path.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((h << 4) | l);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses an `OSC 8;params;uri` sequence, returning `Some(uri)` when opening or `None` when closing.
pub fn parse_osc8_uri(params: &[&[u8]]) -> Option<String> {
    if params.len() < 3 {
        return None;
    }
    let uri = std::str::from_utf8(params[2]).ok()?.trim();
    if uri.is_empty() {
        None
    } else {
        Some(uri.to_string())
    }
}

/// Parses `OSC 9;<msg>` or `OSC 777;notify;<title>;<body>` into a compact notification string.
pub fn parse_osc_notification(params: &[&[u8]]) -> Option<String> {
    match params.first().copied()? {
        b"9" if params.len() >= 2 => {
            let msg = std::str::from_utf8(params[1]).ok()?.trim();
            // Skip iTerm/ConEmu progress reports (`9;4;...`)
            if msg.is_empty() || msg.starts_with("4;") {
                None
            } else {
                Some(msg.to_string())
            }
        }
        b"777" if params.len() >= 3 && params[1] == b"notify" => {
            let title = std::str::from_utf8(params[2]).ok()?.trim();
            let body = params
                .get(3)
                .and_then(|b| std::str::from_utf8(b).ok())
                .map(str::trim)
                .unwrap_or("");
            if body.is_empty() {
                (!title.is_empty()).then(|| title.to_string())
            } else if title.is_empty() {
                Some(body.to_string())
            } else {
                Some(format!("{title}: {body}"))
            }
        }
        _ => None,
    }
}
