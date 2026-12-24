use crate::ip;
use crate::ip::TargetNode;
use crate::world_seed::WorldSeed;
use bashkit::{FileSystem, InMemoryFs, OverlayFs};
use futures_util::future::join_all;
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;
use tokio::task::JoinSet;
use crate::exploits::exploit_db::{apply_random_exploit, ExploitType};

#[derive(Clone, Debug)]
pub struct SimulatedKeyPair {
    pub private_key: String,
    pub public_key: String,
}

pub struct Node {
    pub machine: &'static TargetNode,
    pub fs: Arc<OverlayFs>,
    pub is_online: bool,
    pub alerted: bool,
    pub exploits: Vec<(ExploitType, &'static TargetNode)>
}

impl Node {
    pub fn boot_up(&mut self) {
        self.is_online = true;
    }
}

impl Node {
    pub fn city(&self) -> &'static str {
        self.machine.city
    }
}

impl Node {
    pub fn shut_down(&mut self) {
        self.is_online = false;
    }
}

impl Node {
    pub fn hostname(&self) -> &'static str {
        self.machine.hostname
    }
}

impl Node {
    pub fn ip(&self) -> Ipv4Addr {
        self.machine.ip
    }
}

impl Node {
    pub async fn new(machine: &'static TargetNode, world_seed: Arc<WorldSeed>) -> Self {
        let base = Arc::new(InMemoryFs::new());
        let key_pair = world_seed.key_for(machine);
        seed_machine_base(&base, machine, key_pair).await;

        // 2. Wrap in a writable OverlayFs shared across all sessions on this host

        Self {
            machine,
            is_online: true,
            alerted: false,
            fs: Arc::new(OverlayFs::new(base)),
            exploits: Vec::new(),
        }
    }
}
async fn seed_machine_base(
    fs: &Arc<InMemoryFs>,
    machine: &'static TargetNode,
    key_pair: &SimulatedKeyPair,
) {
    let _ = fs.mkdir(Path::new("/etc"), true).await;
    let _ = fs.mkdir(Path::new("/etc/ssh"), true).await;
    let _ = fs.mkdir(Path::new("/var/log"), true).await;
    let _ = fs.mkdir(Path::new("/root"), true).await;
    let _ = fs.mkdir(Path::new("/root/.ssh"), true).await;
    let motd = format!("Welcome to {}\nAuthorized access only.\n", machine.hostname);
    let _ = fs.write_file(Path::new("/etc/motd"), motd.as_bytes()).await;
    let _ = fs
        .write_file(Path::new("/etc/ssh/credentials"), b"root:toor\n")
        .await;
    let _ = fs
        .write_file(Path::new("/root/.ssh/authorized_keys"), b"")
        .await;
    let _ = fs
        .write_file(
            Path::new("/var/log/auth.log"),
            b"sshd[412]: Server listening on 0.0.0.0 port 22.\n",
        )
        .await;

    let _ = fs
        .write_file(
            Path::new("/root/.ssh/id_simulated"),
            key_pair.private_key.as_bytes(),
        )
        .await;
    let _ = fs
        .write_file(
            Path::new("/root/.ssh/id_simulated.pub"),
            key_pair.public_key.as_bytes(),
        )
        .await;


}

pub async fn seed_all_nodes(world_seed: Arc<WorldSeed>) -> HashMap<Ipv4Addr, Node> {
    let mut set = JoinSet::new();

    for node in ip::TARGET_NODES.iter() {
        let ws = world_seed.clone();
        set.spawn(async move {
            let created = Node::new(node, ws).await;
            (node.ip, created)
        });
    }

    let mut nodes = HashMap::with_capacity(ip::TARGET_NODES.len());
    while let Some(res) = set.join_next().await {
        let (ip, created) = res.expect("node init task panicked");
        nodes.insert(ip, created);
    }

    debug_assert_eq!(
        nodes.len(),
        ip::TARGET_NODES.len(),
        "Duplicate IP addresses found in TARGET_NODES"
    );

    for (from_ip, to_ip, difficulty) in world_seed.node_adjacency_list {
        if from_ip == to_ip {
            continue;
        }
        // get_many_mut (nightly) or remove/re-insert / split borrows via indices
        if let (Some(mut from), Some(mut to)) = (nodes.remove(&from_ip), nodes.remove(&to_ip)) {
            apply_random_exploit(&mut from, &mut to, &world_seed, difficulty, rng);
            nodes.insert(from_ip, from);
            nodes.insert(to_ip, to);
        }
    }

    nodes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exploits::exploit_db::DifficultyLevel;
    use crate::ip::TARGET_NODES;
    use crate::world_seed::WorldSeed;
    use std::collections::HashSet;

    #[test]
    fn world_seed_generates_a_distinct_keypair_for_each_machine() {
        let seed = WorldSeed::generate(DifficultyLevel::Easy);
        let private_keys = seed
            .ssh_keys
            .values()
            .map(|pair| pair.private_key.as_str())
            .collect::<HashSet<_>>();

        assert_eq!(seed.ssh_keys.len(), TARGET_NODES.len());
        assert_eq!(private_keys.len(), TARGET_NODES.len());
        for pair in seed.ssh_keys.values() {
            let private_id = pair
                .private_key
                .trim()
                .strip_prefix("SIMULATED-PRIVATE-KEY:");
            let public_id = pair.public_key.trim().strip_prefix("SIMULATED-PUBLIC-KEY:");
            assert!(private_id.is_some());
            assert_eq!(private_id, public_id);
        }
    }

    #[test]
    fn node_seeding_writes_generated_keys_to_its_virtual_filesystem() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let seed = WorldSeed::generate(DifficultyLevel::Easy);
        let machine = &TARGET_NODES[0];
        let node = Node::new(machine, Arc::new(seed));

        let private_key = rt
            .block_on(node.fs.read_file(Path::new("/root/.ssh/id_simulated")))
            .unwrap();
        let public_key = rt
            .block_on(node.fs.read_file(Path::new("/root/.ssh/id_simulated.pub")))
            .unwrap();

        assert_eq!(private_key, seed.key_for(machine).private_key.as_bytes());
        assert_eq!(public_key, seed.key_for(machine).public_key.as_bytes());
    }
}
