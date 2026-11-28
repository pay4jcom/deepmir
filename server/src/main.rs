//! DeepMir 战斗服入口：UDP 收包 + 60Hz 权威 Tick。

mod net;
mod protocol;
mod sim;
mod world;

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use anyhow::Result;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::net::UdpSocketNonBlocking;
use crate::protocol::{MsgType, PacketHeader, ProtocolError, HEADER_LEN, MAGIC, VERSION};
use crate::sim::CombatSim;
use crate::world::InputCommand;

const TICK_HZ: u32 = 60;
const BIND_ADDR: &str = "0.0.0.0:7777";

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let tick_dt = Duration::from_nanos(1_000_000_000 / u64::from(TICK_HZ));
    let socket = UdpSocketNonBlocking::bind(BIND_ADDR)?;
    let mut sim = CombatSim::new();
    let mut buf = vec![0u8; 2048];

    info!(%BIND_ADDR, tick_hz = TICK_HZ, "DeepMir combat server started");

    let mut next_tick = Instant::now() + tick_dt;

    loop {
        // 1) 尽量排空 socket，把输入喂进模拟器
        loop {
            match socket.recv_from(&mut buf) {
                Ok((size, addr)) => {
                    if let Err(err) = handle_datagram(&mut sim, &socket, addr, &buf[..size]) {
                        warn!(%addr, ?err, "bad datagram");
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.into()),
            }
        }

        // 2) 到达帧点就推进权威世界
        let now = Instant::now();
        if now >= next_tick {
            // 落后太多时追帧，但单次最多追 5 帧，避免螺旋死亡
            let mut steps = 0;
            while now >= next_tick && steps < 5 {
                sim.tick();
                next_tick += tick_dt;
                steps += 1;
            }
            if steps == 5 && Instant::now() >= next_tick {
                // 严重落后：跳到当前，保护实时性
                warn!("server tick fell behind; skipping to now");
                next_tick = Instant::now() + tick_dt;
            }

            broadcast_snapshots(&mut sim, &socket)?;
        } else {
            // 轻微休眠，降低空转 CPU；热路径后续可换成更精细的 wait
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn handle_datagram(
    sim: &mut CombatSim,
    socket: &UdpSocketNonBlocking,
    addr: SocketAddr,
    data: &[u8],
) -> Result<(), ProtocolError> {
    if data.len() < HEADER_LEN {
        return Err(ProtocolError::TooShort);
    }

    let header = PacketHeader::read(data)?;
    if header.magic != MAGIC || header.version != VERSION {
        return Err(ProtocolError::BadHeader);
    }

    let payload = &data[HEADER_LEN..HEADER_LEN + header.payload_len as usize];

    match MsgType::from_u8(header.msg_type) {
        Some(MsgType::Hello) => {
            let player_id = sim.ensure_player(addr);
            let mut out = Vec::with_capacity(HEADER_LEN + 4);
            PacketHeader {
                magic: MAGIC,
                version: VERSION,
                msg_type: MsgType::Welcome as u8,
                seq: 0,
                tick: sim.tick_id(),
                payload_len: 4,
            }
            .write(&mut out);
            out.extend_from_slice(&player_id.to_le_bytes());
            let _ = socket.send_to(&out, addr);
            info!(%addr, player_id, "player hello");
        }
        Some(MsgType::Input) => {
            let cmd = InputCommand::from_bytes(header.seq, header.tick, payload)?;
            sim.push_input(addr, cmd);
        }
        Some(MsgType::Ping) => {
            let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
            PacketHeader {
                magic: MAGIC,
                version: VERSION,
                msg_type: MsgType::Pong as u8,
                seq: header.seq,
                tick: sim.tick_id(),
                payload_len: payload.len() as u16,
            }
            .write(&mut out);
            out.extend_from_slice(payload);
            let _ = socket.send_to(&out, addr);
        }
        _ => return Err(ProtocolError::UnknownType),
    }

    Ok(())
}

fn broadcast_snapshots(sim: &mut CombatSim, socket: &UdpSocketNonBlocking) -> Result<()> {
    let tick = sim.tick_id();
    let payload = sim.build_snapshot_payload();
    let peers: Vec<_> = sim.peer_addrs();

    for addr in peers {
        let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
        PacketHeader {
            magic: MAGIC,
            version: VERSION,
            msg_type: MsgType::Snapshot as u8,
            seq: tick,
            tick,
            payload_len: payload.len() as u16,
        }
        .write(&mut out);
        out.extend_from_slice(&payload);
        let _ = socket.send_to(&out, addr);
    }

    Ok(())
}
