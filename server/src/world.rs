//! 世界实体与输入结构。

use std::net::SocketAddr;

use crate::protocol::ProtocolError;

#[derive(Debug, Clone)]
pub struct Player {
    pub id: u32,
    pub addr: SocketAddr,
    pub x_mm: i32,
    pub y_mm: i32,
    pub yaw_cdeg: i16, // 0.1°
    pub hp: u16,
    pub flags: u16,
    pub last_input: Option<InputCommand>,
}

#[derive(Debug, Clone, Copy)]
pub struct InputCommand {
    pub seq: u32,
    pub client_tick: u32,
    pub buttons: u16,
    pub move_x: i16,
    pub move_y: i16,
    pub aim_yaw: i16,
    pub client_time_ms: u32,
}

impl InputCommand {
    pub fn from_bytes(seq: u32, client_tick: u32, payload: &[u8]) -> Result<Self, ProtocolError> {
        // buttons(u16) move_x(i16) move_y(i16) aim_yaw(i16) client_time_ms(u32) = 12 bytes
        if payload.len() < 12 {
            return Err(ProtocolError::BadPayload);
        }
        Ok(Self {
            seq,
            client_tick,
            buttons: u16::from_le_bytes([payload[0], payload[1]]),
            move_x: i16::from_le_bytes([payload[2], payload[3]]),
            move_y: i16::from_le_bytes([payload[4], payload[5]]),
            aim_yaw: i16::from_le_bytes([payload[6], payload[7]]),
            client_time_ms: u32::from_le_bytes(payload[8..12].try_into().unwrap()),
        })
    }
}

pub const FLAG_ATTACKING: u16 = 1 << 0;
pub const FLAG_HIT: u16 = 1 << 1;
pub const FLAG_DEAD: u16 = 1 << 2;
