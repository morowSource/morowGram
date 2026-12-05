//! DNS wire-format codec (RFC 1035). Used by the DoH/DoT resolver.

use std::net::{Ipv4Addr, Ipv6Addr};

pub const TYPE_A: u16 = 1;
pub const TYPE_CNAME: u16 = 5;
pub const TYPE_TXT: u16 = 16;
pub const TYPE_AAAA: u16 = 28;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DnsError {
    #[error("message too short")]
    Short,
    #[error("invalid name encoding")]
    BadName,
    #[error("compression pointer loop")]
    Loop,
    #[error("invalid label length")]
    Label,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RData {
    A(Ipv4Addr),
    Aaaa(Ipv6Addr),
    Cname(String),
    Txt(Vec<u8>),
    Raw(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub name: String,
    pub rtype: u16,
    pub ttl: u32,
    pub data: RData,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: u16,
    pub rcode: u8,
    pub answers: Vec<Answer>,
}

/// Encode a domain name into DNS label format (no compression).
pub fn encode_name(name: &str, out: &mut Vec<u8>) -> Result<(), DnsError> {
    let name = name.trim_end_matches('.');
    if name.is_empty() {
        out.push(0);
        return Ok(());
    }
    for label in name.split('.') {
        let bytes = label.as_bytes();
        if bytes.is_empty() || bytes.len() > 63 {
            return Err(DnsError::Label);
        }
        out.push(bytes.len() as u8);
        out.extend_from_slice(bytes);
    }
    out.push(0);
    Ok(())
}

/// Build a DNS query message with recursion desired.
pub fn build_query(id: u16, name: &str, qtype: u16) -> Result<Vec<u8>, DnsError> {
    let mut msg = Vec::with_capacity(32);
    msg.extend_from_slice(&id.to_be_bytes());
    msg.extend_from_slice(&0x0100u16.to_be_bytes()); // RD
    msg.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    msg.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT
    msg.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    msg.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT
    encode_name(name, &mut msg)?;
    msg.extend_from_slice(&qtype.to_be_bytes());
    msg.extend_from_slice(&1u16.to_be_bytes()); // IN class
    Ok(msg)
}

/// Decode a (possibly compressed) domain name starting at `start`. Returns the name and the
/// position immediately after the name in the original stream.
pub fn parse_name(data: &[u8], start: usize) -> Result<(String, usize), DnsError> {
    let mut labels: Vec<String> = Vec::new();
    let mut pos = start;
    let mut end_pos = start;
    let mut jumped = false;
    let mut hops = 0usize;
    loop {
        if pos >= data.len() {
            return Err(DnsError::Short);
        }
        let len = data[pos] as usize;
        if len == 0 {
            if !jumped {
                end_pos = pos + 1;
            }
            break;
        }
        if len & 0xC0 == 0xC0 {
            if pos + 1 >= data.len() {
                return Err(DnsError::Short);
            }
            let ptr = (((len & 0x3f) as usize) << 8) | data[pos + 1] as usize;
            if !jumped {
                end_pos = pos + 2;
                jumped = true;
            }
            hops += 1;
            if hops > 128 {
                return Err(DnsError::Loop);
            }
            pos = ptr;
            continue;
        }
        if pos + 1 + len > data.len() {
            return Err(DnsError::Short);
        }
        let label = String::from_utf8_lossy(&data[pos + 1..pos + 1 + len]).into_owned();
        labels.push(label);
        pos += 1 + len;
        if !jumped {
            end_pos = pos;
        }
    }
    Ok((labels.join("."), end_pos))
}

fn read_u16(data: &[u8], pos: usize) -> Result<u16, DnsError> {
    if pos + 2 > data.len() {
        return Err(DnsError::Short);
    }
    Ok(u16::from_be_bytes([data[pos], data[pos + 1]]))
}

fn read_u32(data: &[u8], pos: usize) -> Result<u32, DnsError> {
    if pos + 4 > data.len() {
        return Err(DnsError::Short);
    }
    Ok(u32::from_be_bytes([
        data[pos],
        data[pos + 1],
        data[pos + 2],
        data[pos + 3],
    ]))
}

/// Parse a DNS response message.
pub fn parse_message(data: &[u8]) -> Result<Message, DnsError> {
    if data.len() < 12 {
        return Err(DnsError::Short);
    }
    let id = read_u16(data, 0)?;
    let flags = read_u16(data, 2)?;
    let rcode = (flags & 0x000f) as u8;
    let qd = read_u16(data, 4)? as usize;
    let an = read_u16(data, 6)? as usize;
    let mut pos = 12;

    for _ in 0..qd {
        let (_name, next) = parse_name(data, pos)?;
        pos = next + 4; // QTYPE + QCLASS
        if pos > data.len() {
            return Err(DnsError::Short);
        }
    }

    let mut answers = Vec::with_capacity(an);
    for _ in 0..an {
        let (name, next) = parse_name(data, pos)?;
        pos = next;
        let rtype = read_u16(data, pos)?;
        let _rclass = read_u16(data, pos + 2)?;
        let ttl = read_u32(data, pos + 4)?;
        let rdlen = read_u16(data, pos + 8)? as usize;
        let rd_start = pos + 10;
        if rd_start + rdlen > data.len() {
            return Err(DnsError::Short);
        }
        let rdata = &data[rd_start..rd_start + rdlen];
        let parsed = match rtype {
            TYPE_A if rdlen == 4 => RData::A(Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3])),
            TYPE_AAAA if rdlen == 16 => {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(rdata);
                RData::Aaaa(Ipv6Addr::from(octets))
            }
            TYPE_CNAME => {
                let (cname, _) = parse_name(data, rd_start)?;
                RData::Cname(cname)
            }
            TYPE_TXT => {
                // Concatenate length-prefixed character-strings.
                let mut txt = Vec::new();
                let mut i = 0;
                while i < rdata.len() {
                    let l = rdata[i] as usize;
                    i += 1;
                    if i + l > rdata.len() {
                        break;
                    }
                    txt.extend_from_slice(&rdata[i..i + l]);
                    i += l;
                }
                RData::Txt(txt)
            }
            _ => RData::Raw(rdata.to_vec()),
        };
        answers.push(Answer {
            name,
            rtype,
            ttl,
            data: parsed,
        });
        pos = rd_start + rdlen;
    }

    Ok(Message { id, rcode, answers })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_roundtrip_via_query() {
        let q = build_query(0x1234, "example.com", TYPE_A).unwrap();
        let msg = parse_message(&q).unwrap();
        assert_eq!(msg.id, 0x1234);
        assert_eq!(msg.rcode, 0);
        assert!(msg.answers.is_empty());
        // Header sanity.
        assert_eq!(&q[0..2], &[0x12, 0x34]);
        assert_eq!(u16::from_be_bytes([q[4], q[5]]), 1);
    }

    #[test]
    fn encode_rejects_bad_label() {
        let mut v = Vec::new();
        assert_eq!(encode_name("a..b", &mut v), Err(DnsError::Label));
        let long = "a".repeat(64);
        assert_eq!(encode_name(&long, &mut v), Err(DnsError::Label));
    }

    fn response_with_a() -> Vec<u8> {
        // Header: id=0xabcd, flags=0x8180 (standard response, RD+RA), QD=1, AN=1.
        let mut m = Vec::new();
        m.extend_from_slice(&[0xab, 0xcd, 0x81, 0x80, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00]);
        encode_name("example.com", &mut m).unwrap();
        m.extend_from_slice(&TYPE_A.to_be_bytes());
        m.extend_from_slice(&1u16.to_be_bytes());
        // Answer: pointer to offset 12, type A, class IN, ttl 300, rdlen 4, 93.184.216.34
        m.extend_from_slice(&[0xC0, 0x0C]);
        m.extend_from_slice(&TYPE_A.to_be_bytes());
        m.extend_from_slice(&1u16.to_be_bytes());
        m.extend_from_slice(&300u32.to_be_bytes());
        m.extend_from_slice(&4u16.to_be_bytes());
        m.extend_from_slice(&[93, 184, 216, 34]);
        m
    }

    #[test]
    fn parse_a_record() {
        let msg = parse_message(&response_with_a()).unwrap();
        assert_eq!(msg.id, 0xabcd);
        assert_eq!(msg.answers.len(), 1);
        let a = &msg.answers[0];
        assert_eq!(a.name, "example.com");
        assert_eq!(a.ttl, 300);
        assert_eq!(a.data, RData::A(Ipv4Addr::new(93, 184, 216, 34)));
    }

    #[test]
    fn truncated_fails() {
        let r = response_with_a();
        assert_eq!(parse_message(&r[..10]), Err(DnsError::Short));
    }

    #[test]
    fn compression_loop_detected() {
        // Name at offset 12 points to itself.
        let mut m = vec![0u8; 12];
        m[4] = 0; // qd=0
        m.push(0xC0);
        m.push(0x0C);
        m.extend_from_slice(&[0, 1, 0, 1, 0, 0, 0, 1, 0, 4, 1, 2, 3, 4]);
        // ANCOUNT=1
        m[6] = 0;
        m[7] = 1;
        assert_eq!(parse_message(&m), Err(DnsError::Loop));
    }
}
