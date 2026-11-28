//! 二进制协议编解码（与 docs/protocol.md 对齐）。

use std::io::Write;

pub const MAGIC: u16 = 0x444D; // "DM"
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 2 + 1 + 1 + 4 + 4 + 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MsgType {
    Hello = 1,
    Input = 2,
    Ping = 3,
    Welcome = 129,
    Snapshot = 130,
    Pong = 131,
    Event = 132,
}

impl MsgType {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Hello),
            2 => Some(Self::Input),
            3 => Some(Self::Ping),
            129 => Some(Self::Welcome),
            130 => Some(Self::Snapshot),
            131 => Some(Self::Pong),
            132 => Some(Self::Event),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PacketHeader {
    pub magic: u16,
    pub version: u8,
    pub msg_type: u8,
    pub seq: u32,
    pub tick: u32,
    pub payload_len: u16,
}

impl PacketHeader {
    pub fn read(data: &[u8]) -> Result<Self, ProtocolError> {
        if data.len() < HEADER_LEN {
            return Err(ProtocolError::TooShort);
        }
        let magic = u16::from_le_bytes([data[0], data[1]]);
        let version = data[2];
        let msg_type = data[3];
        let seq = u32::from_le_bytes(data[4..8].try_into().unwrap());
        let tick = u32::from_le_bytes(data[8..12].try_into().unwrap());
        let payload_len = u16::from_le_bytes([data[12], data[13]]);
        if data.len() < HEADER_LEN + payload_len as usize {
            return Err(ProtocolError::TruncatedPayload);
        }
        Ok(Self {
            magic,
            version,
            msg_type,
            seq,
            tick,
            payload_len,
        })
    }

    pub fn write(self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.magic.to_le_bytes());
        out.push(self.version);
        out.push(self.msg_type);
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.payload_len.to_le_bytes());
    }
}

#[derive(Debug)]
pub enum ProtocolError {
    TooShort,
    TruncatedPayload,
    BadHeader,
    UnknownType,
    BadPayload,
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "packet too short"),
            Self::TruncatedPayload => write!(f, "truncated payload"),
            Self::BadHeader => write!(f, "bad magic/version"),
            Self::UnknownType => write!(f, "unknown msg type"),
            Self::BadPayload => write!(f, "bad payload"),
        }
    }
}

impl std::error::Error for ProtocolError {}

/// 方便测试写出完整包。
#[allow(dead_code)]
pub fn encode_packet(msg_type: MsgType, seq: u32, tick: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    PacketHeader {
        magic: MAGIC,
        version: VERSION,
        msg_type: msg_type as u8,
        seq,
        tick,
        payload_len: payload.len() as u16,
    }
    .write(&mut out);
    out.write_all(payload).ok();
    out
}
