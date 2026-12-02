use super::*;

const TXID: TransactionId = *b"0123456789abcdef";

fn request(msg_type: u16, attrs: &[u8]) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&msg_type.to_be_bytes());
    buf.extend_from_slice(&(attrs.len() as u16).to_be_bytes());
    buf.extend_from_slice(&TXID);
    buf.extend_from_slice(attrs);
    buf
}

fn change_request(flags: u32) -> Vec<u8> {
    let mut attr = vec![0x00, 0x03, 0x00, 0x04];
    attr.extend_from_slice(&flags.to_be_bytes());
    attr
}

#[test]
fn legacy_request_is_accepted() {
    assert_eq!(parse_request(&request(BINDING_REQUEST, &[])), Ok(TXID));
}

#[test]
fn rfc5389_request_echoes_cookie_inside_txid() {
    let mut buf = request(BINDING_REQUEST, &[]);
    buf[4..8].copy_from_slice(&MAGIC_COOKIE.to_be_bytes());
    let txid = parse_request(&buf).unwrap();
    assert_eq!(&txid[..4], &MAGIC_COOKIE.to_be_bytes());
    assert_eq!(&txid[4..], &TXID[4..]);
}

#[test]
fn change_ip_is_answered_but_change_port_is_dropped() {
    let buf = request(BINDING_REQUEST, &change_request(0x4));
    assert_eq!(parse_request(&buf), Ok(TXID));
    for flags in [0x2, 0x6] {
        let buf = request(BINDING_REQUEST, &change_request(flags));
        assert_eq!(parse_request(&buf), Err(ParseError::ChangePortRequested));
    }
}

#[test]
fn change_request_with_zero_flags_is_accepted() {
    let buf = request(BINDING_REQUEST, &change_request(0));
    assert_eq!(parse_request(&buf), Ok(TXID));
}

#[test]
fn unknown_attributes_are_ignored_and_padding_respected() {
    let attrs = [0x80, 0x99, 0x00, 0x03, 1, 2, 3, 0];
    assert_eq!(parse_request(&request(BINDING_REQUEST, &attrs)), Ok(TXID));
}

#[test]
fn bad_lengths_are_dropped() {
    let mut buf = request(BINDING_REQUEST, &change_request(0));
    buf.pop();
    assert_eq!(parse_request(&buf), Err(ParseError::BadLength));
    let mut buf = request(BINDING_REQUEST, &[]);
    buf[3] = 3;
    buf.extend_from_slice(&[0, 0, 0]);
    assert_eq!(parse_request(&buf), Err(ParseError::BadLength));
    assert_eq!(parse_request(&[0u8; 10]), Err(ParseError::TooShort));
}

#[test]
fn oversized_payload_is_dropped() {
    let attrs = vec![0u8; 552];
    let buf = request(BINDING_REQUEST, &attrs);
    assert_eq!(parse_request(&buf), Err(ParseError::BadLength));
}

#[test]
fn attribute_overrunning_payload_is_dropped() {
    let attrs = [0x80, 0x99, 0x00, 0x20, 0, 0, 0, 0];
    let buf = request(BINDING_REQUEST, &attrs);
    assert_eq!(parse_request(&buf), Err(ParseError::BadAttribute));
}

#[test]
fn non_binding_type_is_dropped() {
    let buf = request(0x0101, &[]);
    assert_eq!(
        parse_request(&buf),
        Err(ParseError::NotBindingRequest(0x0101))
    );
}

#[test]
fn response_layout_matches_hand_computed_bytes() {
    let client = SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 54321);
    let resp = build_response(&TXID, client, Ipv4Addr::new(203, 0, 113, 9), 3478);
    assert_eq!(resp.len(), 88);
    assert_eq!(&resp[0..4], &[0x01, 0x01, 0x00, 68]);
    assert_eq!(&resp[4..20], &TXID);
    // MAPPED-ADDRESS: 192.0.2.1:54321 (0xD431)
    assert_eq!(&resp[20..32], &[0, 1, 0, 8, 0, 1, 0xD4, 0x31, 192, 0, 2, 1]);
    // SOURCE-ADDRESS and CHANGED-ADDRESS: 203.0.113.9:3478 (0x0D96)
    let own = [0, 1, 0x0D, 0x96, 203, 0, 113, 9];
    assert_eq!(&resp[32..36], &[0, 4, 0, 8]);
    assert_eq!(&resp[36..44], &own);
    assert_eq!(&resp[44..48], &[0, 5, 0, 8]);
    assert_eq!(&resp[48..56], &own);
    // XOR-MAPPED-ADDRESS, keyed by txid[0..4] = "0123" = 0x30313233 (Vovida):
    // port 0xD431^0x3031=0xE400, ip c0000201^30313233=f0313032
    assert_eq!(
        &resp[56..68],
        &[0x80, 0x20, 0, 8, 0, 1, 0xE4, 0x00, 0xF0, 0x31, 0x30, 0x32]
    );
    // SOFTWARE
    assert_eq!(&resp[68..72], &[0x80, 0x22, 0, 16]);
    assert_eq!(&resp[72..88], b"Vovida.org 0.96\0");
}

#[test]
fn push_attr_pads_with_nuls() {
    let mut out = Vec::new();
    push_attr(&mut out, ATTR_SOFTWARE, b"abc");
    assert_eq!(out, [0x80, 0x22, 0, 3, b'a', b'b', b'c', 0]);
}
