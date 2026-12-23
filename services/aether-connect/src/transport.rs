//! Noise IK session over TCP with length-prefixed encrypted frames.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use snow::params::NoiseParams;
use snow::{Builder, TransportState};

pub const NOISE_PATTERN: &str = "Noise_IK_25519_ChaChaPoly_BLAKE2s";
const HANDSHAKE_PAYLOAD: &[u8] = b"aether-connect/1";
const MAX_FRAME: usize = 65_535;
const TAG_DATA: u8 = 1;
const TAG_TEXT: u8 = 2;

pub fn noise_params() -> NoiseParams {
    NOISE_PATTERN.parse().expect("the pinned Noise pattern is valid")
}

fn snow_error(error: snow::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("noise: {error}"))
}

/// Check the resolved socket address, not only the hostname string. A
/// `.local` or `.lan` name can be misconfigured or poisoned to resolve to a
/// public IP; its suffix must never bypass the local-network boundary.
fn socket_is_on_link(address: &SocketAddr) -> bool {
    crate::is_on_link(&address.ip().to_string())
}

pub fn tcp_connect(address: &str, port: u16) -> io::Result<TcpStream> {
    let host = if address.contains(':') && !address.starts_with('[') {
        format!("[{address}]:{port}")
    } else {
        format!("{address}:{port}")
    };
    let resolved: Vec<SocketAddr> = host.to_socket_addrs()?.collect();
    if resolved.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "address did not resolve"));
    }
    let mut local_candidates = resolved.into_iter().filter(socket_is_on_link);
    let mut attempted = false;
    for socket_address in local_candidates.by_ref() {
        attempted = true;
        if let Ok(stream) = TcpStream::connect_timeout(&socket_address, Duration::from_secs(3)) {
            let _ = stream.set_nodelay(true);
            return Ok(stream);
        }
    }
    if !attempted {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "hostname resolved only to addresses outside the local network",
        ));
    }
    Err(io::Error::new(io::ErrorKind::ConnectionRefused, "no local address accepted the connection"))
}

pub enum Message {
    Data(Vec<u8>),
    Text(String),
}

pub struct Session {
    stream: TcpStream,
    noise: TransportState,
    pub remote_static: [u8; 32],
    pub handshake_hash: Vec<u8>,
}

impl Session {
    /// Initiator side of a Noise IK handshake. The responder's static key must
    /// come from discovery (`pk=`) or from the stored device record.
    pub fn connect(stream: TcpStream, local_private: &[u8; 32], remote_public: &[u8; 32]) -> io::Result<Self> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let mut stream = stream;
        let mut handshake = Builder::new(noise_params())
            .local_private_key(local_private)
            .map_err(snow_error)?
            .remote_public_key(remote_public)
            .map_err(snow_error)?
            .build_initiator()
            .map_err(snow_error)?;
        let mut buffer = vec![0u8; MAX_FRAME];
        let length = handshake.write_message(HANDSHAKE_PAYLOAD, &mut buffer).map_err(snow_error)?;
        write_raw(&mut stream, &buffer[..length])?;
        let frame = read_raw(&mut stream)?;
        let payload_length = handshake.read_message(&frame, &mut buffer).map_err(snow_error)?;
        if &buffer[..payload_length] != HANDSHAKE_PAYLOAD {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected handshake reply"));
        }
        let handshake_hash = handshake.get_handshake_hash().to_vec();
        let noise = handshake.into_transport_mode().map_err(snow_error)?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        Ok(Self { stream, noise, remote_static: *remote_public, handshake_hash })
    }

    /// Responder side of a Noise IK handshake. For IK the responder learns the
    /// initiator's static key from the first handshake message.
    pub fn accept(stream: TcpStream, local_private: &[u8; 32]) -> io::Result<Self> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let mut stream = stream;
        let mut handshake = Builder::new(noise_params())
            .local_private_key(local_private)
            .map_err(snow_error)?
            .build_responder()
            .map_err(snow_error)?;
        let frame = read_raw(&mut stream)?;
        let mut buffer = vec![0u8; MAX_FRAME];
        let payload_length = handshake.read_message(&frame, &mut buffer).map_err(snow_error)?;
        if &buffer[..payload_length] != HANDSHAKE_PAYLOAD {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected handshake payload"));
        }
        let remote = handshake
            .get_remote_static()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "handshake carried no static key"))?;
        if remote.len() != 32 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "static key is not 32 bytes"));
        }
        let mut remote_static = [0u8; 32];
        remote_static.copy_from_slice(remote);
        let length = handshake.write_message(HANDSHAKE_PAYLOAD, &mut buffer).map_err(snow_error)?;
        write_raw(&mut stream, &buffer[..length])?;
        let handshake_hash = handshake.get_handshake_hash().to_vec();
        let noise = handshake.into_transport_mode().map_err(snow_error)?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        Ok(Self { stream, noise, remote_static, handshake_hash })
    }

    pub fn send_text(&mut self, line: &str) -> io::Result<()> {
        let mut payload = Vec::with_capacity(line.len() + 1);
        payload.push(TAG_TEXT);
        payload.extend_from_slice(line.as_bytes());
        self.send(&payload)
    }

    pub fn send_data(&mut self, data: &[u8]) -> io::Result<()> {
        let mut payload = Vec::with_capacity(data.len() + 1);
        payload.push(TAG_DATA);
        payload.extend_from_slice(data);
        self.send(&payload)
    }

    fn send(&mut self, payload: &[u8]) -> io::Result<()> {
        if payload.len() > MAX_FRAME - 64 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "frame is too large"));
        }
        let mut buffer = vec![0u8; payload.len() + 32];
        let length = self.noise.write_message(payload, &mut buffer).map_err(snow_error)?;
        write_raw(&mut self.stream, &buffer[..length])
    }

    pub fn recv(&mut self) -> io::Result<Message> {
        let frame = read_raw(&mut self.stream)?;
        let mut buffer = vec![0u8; frame.len() + 32];
        let length = self.noise.read_message(&frame, &mut buffer).map_err(snow_error)?;
        if length == 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "empty frame"));
        }
        match buffer[0] {
            TAG_DATA => Ok(Message::Data(buffer[1..length].to_vec())),
            TAG_TEXT => {
                let text = String::from_utf8(buffer[1..length].to_vec())
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "text frame is not UTF-8"))?;
                Ok(Message::Text(text))
            }
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, "unknown frame type")),
        }
    }

    pub fn recv_text(&mut self) -> io::Result<String> {
        match self.recv()? {
            Message::Text(text) => Ok(text),
            Message::Data(_) => Err(io::Error::new(io::ErrorKind::InvalidData, "expected a text frame")),
        }
    }
}

fn write_raw(stream: &mut TcpStream, frame: &[u8]) -> io::Result<()> {
    if frame.len() > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "frame is too large"));
    }
    stream.write_all(&(frame.len() as u32).to_be_bytes())?;
    stream.write_all(frame)?;
    stream.flush()
}

fn read_raw(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut length_bytes = [0u8; 4];
    stream.read_exact(&mut length_bytes)?;
    let length = u32::from_be_bytes(length_bytes) as usize;
    if length == 0 || length > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame length is out of range"));
    }
    let mut frame = vec![0u8; length];
    stream.read_exact(&mut frame)?;
    Ok(frame)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_socket_addresses_must_be_local_not_just_local_looking_hostnames() {
        for address in [
            "192.168.1.20:41338".parse::<SocketAddr>().unwrap(),
            "10.0.0.8:41338".parse::<SocketAddr>().unwrap(),
            "[fe80::1]:41338".parse::<SocketAddr>().unwrap(),
            "[fd00::1]:41338".parse::<SocketAddr>().unwrap(),
            "127.0.0.1:41338".parse::<SocketAddr>().unwrap(),
        ] {
            assert!(socket_is_on_link(&address), "{address} should be allowed");
        }
        for address in [
            "8.8.8.8:41338".parse::<SocketAddr>().unwrap(),
            "203.0.113.9:41338".parse::<SocketAddr>().unwrap(),
            "[2606:4700::1111]:41338".parse::<SocketAddr>().unwrap(),
        ] {
            assert!(!socket_is_on_link(&address), "{address} must be blocked");
        }
    }
}
