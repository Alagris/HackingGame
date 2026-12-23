use crate::ip::TargetNode;
use bashkit::{FileSystem, InMemoryFs, OverlayFs};
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;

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
    pub vulnerabilities: Vec<&'static str>,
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
    pub fn new(
        machine: &'static TargetNode,
        rt: &tokio::runtime::Runtime,
        key_pair: &SimulatedKeyPair,
    ) -> Self {
        let base = Arc::new(InMemoryFs::new());
        rt.block_on(seed_machine_base(&base, machine, key_pair));

        // 2. Wrap in a writable OverlayFs shared across all sessions on this host

        Self {
            machine,
            is_online: true,
            alerted: false,
            vulnerabilities: Vec::new(),
            fs: Arc::new(OverlayFs::new(base)),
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
        let node = Node::new(machine, &rt, seed.key_for(machine));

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
