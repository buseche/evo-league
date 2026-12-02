use std::net::{Ipv4Addr, SocketAddrV4};

use thiserror::Error;

pub const BINDING_REQUEST: u16 = 0x0001;
pub const BINDING_RESPONSE: u16 = 0x0101;
pub const MAGIC_COOKIE: u32 = 0x2112_A442;

const ATTR_MAPPED_ADDRESS: u16 = 0x0001;
const ATTR_CHANGE_REQUEST: u16 = 0x0003;
const ATTR_SOURCE_ADDRESS: u16 = 0x0004;
const ATTR_CHANGED_ADDRESS: u16 = 0x0005;
const ATTR_XOR_MAPPED_ADDRESS: u16 = 0x8020;
const ATTR_SOFTWARE: u16 = 0x8022;

const HEADER_LEN: usize = 20;
const MAX_PAYLOAD: usize = 548;
// Same banner as the reference Vovida stund (pes6.es), NUL-terminated to 16 bytes.
const CHANGE_PORT_FLAG: u32 = 0x0000_0002;
const SOFTWARE_NAME: &[u8] = b"Vovida.org 0.96\0";

pub type TransactionId = [u8; 16];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("packet shorter than the 20-byte header")]
    TooShort,
    #[error("message type {0:#06x} is not a binding request")]
    NotBindingRequest(u16),
    #[error("invalid length field")]
    BadLength,
    #[error("malformed attribute")]
    BadAttribute,
    #[error("CHANGE-REQUEST with the change-port flag is not answered")]
    ChangePortRequested,
}

pub fn parse_request(buf: &[u8]) -> Result<TransactionId, ParseError> {
    if buf.len() < HEADER_LEN {
        return Err(ParseError::TooShort);
    }
    let msg_type = u16::from_be_bytes([buf[0], buf[1]]);
    if msg_type != BINDING_REQUEST {
        return Err(ParseError::NotBindingRequest(msg_type));
    }
    let len = usize::from(u16::from_be_bytes([buf[2], buf[3]]));
    if len % 4 != 0 || len > MAX_PAYLOAD || buf.len() != HEADER_LEN + len {
        return Err(ParseError::BadLength);
    }
    check_attributes(&buf[HEADER_LEN..])?;
    let mut txid = [0u8; 16];
    txid.copy_from_slice(&buf[4..HEADER_LEN]);
    Ok(txid)
}

// Walks the TLV list; only CHANGE-REQUEST is interpreted, the rest is skipped.
fn check_attributes(mut attrs: &[u8]) -> Result<(), ParseError> {
    while !attrs.is_empty() {
        if attrs.len() < 4 {
            return Err(ParseError::BadAttribute);
        }
        let attr_type = u16::from_be_bytes([attrs[0], attrs[1]]);
        let attr_len = usize::from(u16::from_be_bytes([attrs[2], attrs[3]]));
        let padded = attr_len.div_ceil(4) * 4;
        if attrs.len() < 4 + padded {
            return Err(ParseError::BadAttribute);
        }
        if attr_type == ATTR_CHANGE_REQUEST {
            check_change_request(&attrs[4..4 + attr_len])?;
        }
        attrs = &attrs[4 + padded..];
    }
    Ok(())
}

// Matches what stun.pes6.es does: "change IP" (0x4) alone is answered from the same
// socket, any request with "change port" (0x2) gets no reply.
fn check_change_request(value: &[u8]) -> Result<(), ParseError> {
    let bytes: [u8; 4] = value.try_into().map_err(|_| ParseError::BadAttribute)?;
    if u32::from_be_bytes(bytes) & CHANGE_PORT_FLAG != 0 {
        return Err(ParseError::ChangePortRequested);
    }
    Ok(())
}

pub fn build_response(
    txid: &TransactionId,
    client: SocketAddrV4,
    public_ip: Ipv4Addr,
    local_port: u16,
) -> Vec<u8> {
    let own = SocketAddrV4::new(public_ip, local_port);
    // Vovida stund XORs with the first 4 bytes of the transaction id (pre-RFC 5389
    // draft). For RFC 5389 clients those bytes are the magic cookie, so both agree.
    let key = u32::from_be_bytes([txid[0], txid[1], txid[2], txid[3]]);
    let xor_port = client.port() ^ (key >> 16) as u16;
    let xor_ip = Ipv4Addr::from(u32::from(*client.ip()) ^ key);
    let mut payload = Vec::with_capacity(60);
    push_address(
        &mut payload,
        ATTR_MAPPED_ADDRESS,
        client.ip(),
        client.port(),
    );
    push_address(&mut payload, ATTR_SOURCE_ADDRESS, own.ip(), own.port());
    // Like pes6.es: CHANGED-ADDRESS points at ourselves (single IP, single socket).
    push_address(&mut payload, ATTR_CHANGED_ADDRESS, own.ip(), own.port());
    push_address(&mut payload, ATTR_XOR_MAPPED_ADDRESS, &xor_ip, xor_port);
    push_attr(&mut payload, ATTR_SOFTWARE, SOFTWARE_NAME);

    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&BINDING_RESPONSE.to_be_bytes());
    out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    out.extend_from_slice(txid);
    out.extend_from_slice(&payload);
    out
}

fn push_address(out: &mut Vec<u8>, attr_type: u16, ip: &Ipv4Addr, port: u16) {
    let mut value = [0u8; 8];
    value[1] = 0x01;
    value[2..4].copy_from_slice(&port.to_be_bytes());
    value[4..8].copy_from_slice(&ip.octets());
    push_attr(out, attr_type, &value);
}

fn push_attr(out: &mut Vec<u8>, attr_type: u16, value: &[u8]) {
    out.extend_from_slice(&attr_type.to_be_bytes());
    out.extend_from_slice(&(value.len() as u16).to_be_bytes());
    out.extend_from_slice(value);
    out.resize(out.len() + (4 - value.len() % 4) % 4, 0);
}

#[cfg(test)]
mod tests;
