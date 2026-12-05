//! DoT (DNS-over-TLS, RFC 7858) message framing: 2-byte big-endian length prefix.

pub const MAX_DNS_MESSAGE: usize = 65535;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DotError {
    #[error("message exceeds 65535 bytes")]
    TooLarge,
    #[error("truncated frame")]
    Short,
}

/// Prefix a DNS message with its 2-byte length for a DoT stream.
pub fn frame(wire: &[u8]) -> Result<Vec<u8>, DotError> {
    if wire.len() > MAX_DNS_MESSAGE {
        return Err(DotError::TooLarge);
    }
    let mut out = Vec::with_capacity(2 + wire.len());
    out.extend_from_slice(&(wire.len() as u16).to_be_bytes());
    out.extend_from_slice(wire);
    Ok(out)
}

/// Read the first complete frame out of `bytes`.
pub fn read_frame(bytes: &[u8]) -> Result<Vec<u8>, DotError> {
    if bytes.len() < 2 {
        return Err(DotError::Short);
    }
    let len = u16::from_be_bytes([bytes[0], bytes[1]]) as usize;
    if bytes.len() < 2 + len {
        return Err(DotError::Short);
    }
    Ok(bytes[2..2 + len].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_roundtrip() {
        let msg = b"dns-payload";
        let framed = frame(msg).unwrap();
        assert_eq!(&framed[..2], &(msg.len() as u16).to_be_bytes());
        assert_eq!(read_frame(&framed).unwrap(), msg);
    }

    #[test]
    fn short_frame() {
        assert_eq!(read_frame(&[0]), Err(DotError::Short));
        assert_eq!(read_frame(&[0, 10, 1, 2]), Err(DotError::Short));
    }

    #[test]
    fn too_large() {
        let big = vec![0u8; MAX_DNS_MESSAGE + 1];
        assert_eq!(frame(&big), Err(DotError::TooLarge));
    }
}
