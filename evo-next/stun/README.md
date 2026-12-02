# evo-stun

Minimal UDP STUN responder that mimics `stun.pes6.es` (RFC 3489, Vovida 0.96) for the PES6 client.
The client uses it to discover its public UDP ip:port, which Sixserver relays to room peers.

Replies to Binding Requests only, with MAPPED-ADDRESS, SOURCE-ADDRESS, CHANGED-ADDRESS,
XOR-MAPPED-ADDRESS (legacy 0x8020, XORed with the first 4 bytes of the transaction id, as Vovida
does) and SOFTWARE (`Vovida.org 0.96`). Like pes6.es, a CHANGE-REQUEST with only "change IP" (0x4)
is answered from the same socket; one with "change port" (0x2) and malformed packets are dropped.

## Environment

| Variable | Default | Meaning |
|---|---|---|
| `STUN_PUBLIC_IP` | required | Public IPv4 announced in SOURCE/CHANGED-ADDRESS |
| `STUN_PORTS` | `3478,3479` | Comma-separated UDP ports to bind |
| `RUST_LOG` | `info` | Log filter |

## Client hosts file

```
<STUN_PUBLIC_IP> stun.pes6.es
```

## Firewall

Open UDP 3478-3479 on the host/VPS firewall.

## Verify

```python
import socket, os
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.settimeout(3)
s.sendto(b"\x00\x01\x00\x00" + os.urandom(16), ("SERVER_IP", 3478))
d = s.recvfrom(512)[0]
print(hex(int.from_bytes(d[:2], "big")), len(d))
i = 20
while i < len(d):
    t, l = int.from_bytes(d[i:i+2], "big"), int.from_bytes(d[i+2:i+4], "big")
    print(hex(t), d[i+4:i+4+l].hex()); i += 4 + (l + 3) // 4 * 4
```

Compare the output with the same probe against the public `stun.pes6.es`.
