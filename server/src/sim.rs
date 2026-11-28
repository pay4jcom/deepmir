//! 60Hz 权威战斗模拟（最小可对砍版本）。

use std::collections::HashMap;
use std::net::SocketAddr;

use crate::world::{InputCommand, Player, FLAG_ATTACKING, FLAG_DEAD, FLAG_HIT};

const MOVE_SPEED_MM_PER_TICK: i32 = 80; // ~4.8 m/s @ 60Hz
const ATTACK_RANGE_MM: i32 = 1500;
const ATTACK_DAMAGE: u16 = 10;
const ARENA_HALF_MM: i32 = 20_000;

pub struct CombatSim {
    tick_id: u32,
    next_player_id: u32,
    players: HashMap<u32, Player>,
    addr_to_id: HashMap<SocketAddr, u32>,
}

impl CombatSim {
    pub fn new() -> Self {
        Self {
            tick_id: 0,
            next_player_id: 1,
            players: HashMap::new(),
            addr_to_id: HashMap::new(),
        }
    }

    pub fn tick_id(&self) -> u32 {
        self.tick_id
    }

    pub fn ensure_player(&mut self, addr: SocketAddr) -> u32 {
        if let Some(id) = self.addr_to_id.get(&addr) {
            return *id;
        }
        let id = self.next_player_id;
        self.next_player_id += 1;

        // 简单出生点：按 id 错开
        let spawn_x = ((id as i32) % 4 - 1) * 3000;
        let spawn_y = ((id as i32) % 3 - 1) * 3000;

        self.players.insert(
            id,
            Player {
                id,
                addr,
                x_mm: spawn_x,
                y_mm: spawn_y,
                yaw_cdeg: 0,
                hp: 100,
                flags: 0,
                last_input: None,
            },
        );
        self.addr_to_id.insert(addr, id);
        id
    }

    pub fn push_input(&mut self, addr: SocketAddr, cmd: InputCommand) {
        let Some(id) = self.addr_to_id.get(&addr).copied() else {
            // 未 Hello 的输入直接忽略
            return;
        };
        if let Some(p) = self.players.get_mut(&id) {
            // 只保留更新的 seq，防乱序旧包
            if p.last_input.map(|o| cmd.seq >= o.seq).unwrap_or(true) {
                p.last_input = Some(cmd);
            }
        }
    }

    pub fn peer_addrs(&self) -> Vec<SocketAddr> {
        self.players.values().map(|p| p.addr).collect()
    }

    pub fn tick(&mut self) {
        self.tick_id = self.tick_id.wrapping_add(1);

        // 清瞬时标记
        for p in self.players.values_mut() {
            p.flags &= !(FLAG_ATTACKING | FLAG_HIT);
        }

        // 移动
        let ids: Vec<u32> = self.players.keys().copied().collect();
        for id in &ids {
            let Some(p) = self.players.get_mut(id) else {
                continue;
            };
            if p.flags & FLAG_DEAD != 0 {
                continue;
            }
            let Some(input) = p.last_input else {
                continue;
            };

            p.yaw_cdeg = input.aim_yaw;
            let mx = (input.move_x as i32).clamp(-1000, 1000);
            let my = (input.move_y as i32).clamp(-1000, 1000);
            // 近似归一化
            let mag2 = mx * mx + my * my;
            if mag2 > 0 {
                let mag = ((mag2 as f32).sqrt()) as i32;
                let dx = mx * MOVE_SPEED_MM_PER_TICK / mag;
                let dy = my * MOVE_SPEED_MM_PER_TICK / mag;
                p.x_mm = (p.x_mm + dx).clamp(-ARENA_HALF_MM, ARENA_HALF_MM);
                p.y_mm = (p.y_mm + dy).clamp(-ARENA_HALF_MM, ARENA_HALF_MM);
            }

            if input.buttons & 1 != 0 {
                p.flags |= FLAG_ATTACKING;
            }
        }

        // 攻击结算（极简近战扇形近似：距离判定）
        let attackers: Vec<(u32, i32, i32)> = self
            .players
            .values()
            .filter(|p| p.flags & FLAG_ATTACKING != 0 && p.flags & FLAG_DEAD == 0)
            .map(|p| (p.id, p.x_mm, p.y_mm))
            .collect();

        for (aid, ax, ay) in attackers {
            let targets: Vec<u32> = self
                .players
                .values()
                .filter(|t| t.id != aid && t.flags & FLAG_DEAD == 0)
                .filter(|t| dist2(ax, ay, t.x_mm, t.y_mm) <= ATTACK_RANGE_MM * ATTACK_RANGE_MM)
                .map(|t| t.id)
                .collect();

            for tid in targets {
                if let Some(t) = self.players.get_mut(&tid) {
                    t.hp = t.hp.saturating_sub(ATTACK_DAMAGE);
                    t.flags |= FLAG_HIT;
                    if t.hp == 0 {
                        t.flags |= FLAG_DEAD;
                    }
                }
            }
        }
    }

    pub fn build_snapshot_payload(&self) -> Vec<u8> {
        let count = self.players.len().min(255) as u8;
        let mut out = Vec::with_capacity(1 + self.players.len() * 18);
        out.push(count);
        for p in self.players.values().take(count as usize) {
            out.extend_from_slice(&p.id.to_le_bytes());
            out.extend_from_slice(&p.x_mm.to_le_bytes());
            out.extend_from_slice(&p.y_mm.to_le_bytes());
            out.extend_from_slice(&p.yaw_cdeg.to_le_bytes());
            out.extend_from_slice(&p.hp.to_le_bytes());
            out.extend_from_slice(&p.flags.to_le_bytes());
        }
        out
    }
}

fn dist2(ax: i32, ay: i32, bx: i32, by: i32) -> i64 {
    let dx = (ax - bx) as i64;
    let dy = (ay - by) as i64;
    dx * dx + dy * dy
}
