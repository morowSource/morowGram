//! DoH (DNS-over-HTTPS, RFC 8484) HTTP/1.1 message framing.

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum HttpError {
    #[error("malformed HTTP response")]
    Malformed,
    #[error("unexpected status {0}")]
    Status(u16),
    #[error("truncated body")]
    Short,
}

/// Build a DoH POST request carrying a raw DNS message.
pub fn build_doh_request(host: &str, path: &str, wire: &[u8]) -> Vec<u8> {
    let path = if path.is_empty() { "/" } else { path };
    let mut req = Vec::with_capacity(128 + wire.len());
    req.extend_from_slice(format!("POST {path} HTTP/1.1\r\n").as_bytes());
    req.extend_from_slice(format!("Host: {host}\r\n").as_bytes());
    req.extend_from_slice(b"Content-Type: application/dns-message\r\n");
    req.extend_from_slice(b"Accept: application/dns-message\r\n");
    req.extend_from_slice(format!("Content-Length: {}\r\n", wire.len()).as_bytes());
    req.extend_from_slice(b"Connection: close\r\n\r\n");
    req.extend_from_slice(wire);
    req
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|w| w == needle)
}

fn header_value<'a>(headers: &'a str, name: &str) -> Option<&'a str> {
    for line in headers.split("\r\n").skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case(name) {
                return Some(v.trim());
            }
        }
    }
    None
}

fn decode_chunked(mut body: &[u8]) -> Result<Vec<u8>, HttpError> {
    let mut out = Vec::new();
    loop {
        let line_end = find_subslice(body, b"\r\n").ok_or(HttpError::Short)?;
        let size_str = std::str::from_utf8(&body[..line_end]).map_err(|_| HttpError::Malformed)?;
        let size_str = size_str.split(';').next().unwrap_or(size_str).trim();
        let size = usize::from_str_radix(size_str, 16).map_err(|_| HttpError::Malformed)?;
        body = &body[line_end + 2..];
        if size == 0 {
            break;
        }
        if body.len() < size {
            return Err(HttpError::Short);
        }
        out.extend_from_slice(&body[..size]);
        body = &body[size..];
        if body.starts_with(b"\r\n") {
            body = &body[2..];
        }
    }
    Ok(out)
}

/// Parse an HTTP/1.1 response and return its body. Supports Content-Length and chunked encoding.
pub fn parse_http_response(bytes: &[u8]) -> Result<Vec<u8>, HttpError> {
    let head_end = find_subslice(bytes, b"\r\n\r\n").ok_or(HttpError::Malformed)?;
    let head = std::str::from_utf8(&bytes[..head_end]).map_err(|_| HttpError::Malformed)?;
    let status_line = head.lines().next().ok_or(HttpError::Malformed)?;
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or(HttpError::Malformed)?;
    if status != 200 {
        return Err(HttpError::Status(status));
    }
    let body = &bytes[head_end + 4..];

    if let Some(te) = header_value(head, "transfer-encoding") {
        if te.to_ascii_lowercase().contains("chunked") {
            return decode_chunked(body);
        }
    }
    if let Some(cl) = header_value(head, "content-length") {
        let n: usize = cl.parse().map_err(|_| HttpError::Malformed)?;
        if body.len() < n {
            return Err(HttpError::Short);
        }
        return Ok(body[..n].to_vec());
    }
    Ok(body.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_has_headers() {
        let req = build_doh_request("cloudflare-dns.com", "/dns-query", &[1, 2, 3]);
        let s = String::from_utf8_lossy(&req);
        assert!(s.starts_with("POST /dns-query HTTP/1.1\r\n"));
        assert!(s.contains("Host: cloudflare-dns.com\r\n"));
        assert!(s.contains("Content-Type: application/dns-message\r\n"));
        assert!(s.contains("Content-Length: 3\r\n"));
        assert!(req.ends_with(&[1, 2, 3]));
    }

    #[test]
    fn parse_content_length() {
        let resp = b"HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: 5\r\n\r\nHELLOextra";
        assert_eq!(parse_http_response(resp).unwrap(), b"HELLO");
    }

    #[test]
    fn parse_chunked() {
        let resp = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nHELLO\r\n5\r\nWORLD\r\n0\r\n\r\n";
        assert_eq!(parse_http_response(resp).unwrap(), b"HELLOWORLD");
    }

    #[test]
    fn non_200_is_error() {
        let resp = b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n";
        assert_eq!(parse_http_response(resp), Err(HttpError::Status(503)));
    }

    #[test]
    fn malformed_head() {
        assert_eq!(parse_http_response(b"garbage"), Err(HttpError::Malformed));
    }
}
