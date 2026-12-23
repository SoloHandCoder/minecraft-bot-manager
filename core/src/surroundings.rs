//! What the server says about the world that Azalea doesn't keep.

use std::collections::HashMap;

use azalea::{
    protocol::packets::game::{ClientboundGamePacket, c_game_event::EventType},
    registry::data::DimensionKind,
};
use tokio::time::Instant;

/// More vehicles than this are not remembered.
const REMEMBER: usize = 4096;

/// The sky's clock. Servers only tell about it now and then, so it has to go
/// on by itself.
struct Clock {
    ticks: f64,
    /// Ticks per tick. 0 when it stands still.
    rate: f64,
    at: Instant,
}

#[derive(Default)]
pub struct Surroundings {
    clocks: HashMap<String, Clock>,
    raining: bool,
    thunder: f32,
    pub difficulty: Option<&'static str>,
    pub dimension: Option<DimensionKind>,
    /// Who sits on what, by the numbers the server gives them.
    riders: HashMap<i32, Vec<i32>>,
}

impl Surroundings {
    pub fn hear(&mut self, packet: &ClientboundGamePacket) {
        match packet {
            ClientboundGamePacket::Login(p) => self.enter(p.common.dimension_type.clone()),
            ClientboundGamePacket::Respawn(p) => self.enter(p.common.dimension_type.clone()),
            ClientboundGamePacket::SetTime(p) => {
                for (clock, state) in &p.clock_updates {
                    let clock = clock.into_ident().to_string();
                    self.clocks.insert(
                        clock,
                        Clock {
                            ticks: state.total_ticks as f64 + f64::from(state.partial_tick),
                            rate: f64::from(state.rate),
                            at: Instant::now(),
                        },
                    );
                }
            }
            ClientboundGamePacket::GameEvent(p) => match p.event {
                EventType::StartRaining => self.raining = true,
                EventType::StopRaining => self.raining = false,
                EventType::RainLevelChange => self.raining = p.param > 0.2,
                EventType::ThunderLevelChange => self.thunder = p.param,
                _ => {}
            },
            ClientboundGamePacket::ChangeDifficulty(p) => {
                self.difficulty = Some(p.difficulty.name());
            }
            ClientboundGamePacket::SetPassengers(p) => {
                let riders: Vec<i32> = p.passengers.iter().map(|id| id.0).collect();
                if riders.is_empty() {
                    self.riders.remove(&p.vehicle.0);
                } else if self.riders.len() < REMEMBER || self.riders.contains_key(&p.vehicle.0) {
                    self.riders.insert(p.vehicle.0, riders);
                }
            }
            ClientboundGamePacket::RemoveEntities(p) => {
                for id in &p.entity_ids {
                    self.riders.remove(&id.0);
                }
            }
            _ => {}
        }
    }

    fn enter(&mut self, dimension: DimensionKind) {
        self.dimension = Some(dimension);
        // The server tells again if it still rains there.
        self.raining = false;
        self.thunder = 0.0;
        self.riders.clear();
    }

    pub fn raining(&self) -> bool {
        self.raining
    }

    pub fn thundering(&self) -> bool {
        self.raining && self.thunder > 0.9
    }

    /// Ticks since the first day began.
    pub fn time(&self) -> Option<u64> {
        let clock = self
            .clocks
            .get("minecraft:overworld")
            .or_else(|| self.clocks.values().next())?;
        let passed = clock.at.elapsed().as_secs_f64() * 20.0 * clock.rate;
        Some((clock.ticks + passed) as u64)
    }

    pub fn riders_of(&self, id: i32) -> Vec<i32> {
        self.riders.get(&id).cloned().unwrap_or_default()
    }

    pub fn vehicle_of(&self, id: i32) -> Option<i32> {
        self.riders
            .iter()
            .find(|(_, riders)| riders.contains(&id))
            .map(|(vehicle, _)| *vehicle)
    }
}
