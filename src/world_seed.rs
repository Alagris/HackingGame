use crate::exploits::exploit_db::{apply_random_exploit, sample_exploit, DifficultyLevel, ExploitType};
use crate::ip::{TargetNode, TARGET_NODES};
use crate::node::{Node, SimulatedKeyPair};
use std::collections::HashMap;
use std::fmt::{Debug, Formatter};
use std::net::Ipv4Addr;
use std::ops::Range;
use rand::RngExt;
use crate::exploits::exploit_db::ExploitType::PlainTextPassword;
use crate::ip;

#[derive(Clone)]
pub struct Link {
    pub from: &'static TargetNode,
    pub to: &'static TargetNode,
    pub difficulty: DifficultyLevel,
    pub exploit: ExploitType
}

impl Debug for Link {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Link {{ from: {}, to: {}, difficulty: {:?}, exploit: {:?} }}",
            self.from.ip, self.to.ip, self.difficulty, self.exploit
        )
    }
}

/// Data generated once when a new game starts, then shared by node seeding and the map.
#[derive(Clone, Debug)]
pub struct WorldSeed {
    pub ssh_keys: HashMap<Ipv4Addr, SimulatedKeyPair>,
    pub node_adjacency_list: Vec<Link>,
}

struct GenerationSettings {
    num_links: Range<usize>,
    link_difficulty_weights: [f32; 3],
}

impl GenerationSettings {
    fn for_difficulty(difficulty: DifficultyLevel) -> Self {
        match difficulty {
            DifficultyLevel::Easy => Self {
                num_links: 5..10,
                link_difficulty_weights: [0.7, 0.2, 0.1],
            },
            DifficultyLevel::Medium => Self {
                num_links: 10..15,
                link_difficulty_weights: [0.3, 0.5, 0.2],
            },
            DifficultyLevel::Hard => Self {
                num_links: 15..20,
                link_difficulty_weights: [0.1, 0.3, 0.6],
            },
        }
    }
}

impl WorldSeed {
    /// Generates simulated keypairs and a random directed network for a new game.
    pub fn generate(game_difficulty: DifficultyLevel, rng: &mut impl rand::Rng) -> Self {
        let ssh_keys = TARGET_NODES
            .iter()
            .map(|machine| {
                let id = format!("{:032x}", rand::random::<u128>());
                (
                    machine.ip,
                    SimulatedKeyPair {
                        private_key: format!("SIMULATED-PRIVATE-KEY:{id}\n"),
                        public_key: format!("SIMULATED-PUBLIC-KEY:{id}\n"),
                    },
                )
            })
            .collect();

        let settings = GenerationSettings::for_difficulty(game_difficulty);
        let link_count = rand::random_range(settings.num_links);
        let mut node_adjacency_list = Vec::with_capacity(link_count);
        for _ in 0..link_count {
            let from_index = rand::random_range(0..TARGET_NODES.len());
            let mut to_index = rand::random_range(0..TARGET_NODES.len() - 1);
            if to_index >= from_index {
                to_index += 1;
            }
            let exploit_difficulty = sample_link_difficulty(settings.link_difficulty_weights, rng);
            node_adjacency_list.push(Link {
                from: &TARGET_NODES[from_index],
                to: &TARGET_NODES[to_index],
                difficulty: exploit_difficulty,
                exploit: sample_exploit(exploit_difficulty, rng).unwrap_or(ExploitType::PlainTextPassword),
            });
        }

        Self {
            ssh_keys,
            node_adjacency_list,
        }
    }

    pub fn key_for(&self, machine: &TargetNode) -> &SimulatedKeyPair {
        self.ssh_keys
            .get(&machine.ip)
            .expect("world seed must contain a keypair for every machine")
    }

}

fn sample_link_difficulty(weights: [f32; 3], rng: &mut impl rand::Rng) -> DifficultyLevel {
    let roll = rng.random::<f32>();
    if roll < weights[0] {
        DifficultyLevel::Easy
    } else if roll < weights[0] + weights[1] {
        DifficultyLevel::Medium
    } else {
        DifficultyLevel::Hard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_seed_has_random_directed_links_and_all_node_keys() {
        let seed = WorldSeed::generate(DifficultyLevel::Medium);

        assert_eq!(seed.ssh_keys.len(), TARGET_NODES.len());
        assert!((10..15).contains(&seed.node_adjacency_list.len()));
        assert!(seed
            .node_adjacency_list
            .iter()
            .all(|link| link.from.ip != link.to.ip));
    }
}
