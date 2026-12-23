use crate::ip::TargetNode;
use crate::node::Node;
use crate::shell::ShellSession;
use bashkit::FileSystem;
use egui_simple_term::{Palette, Terminal};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::mpsc::{Receiver, Sender};
use tokio::runtime::Runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActorId {
    Player,
    LlmAgent,
}

impl ActorId {
    pub fn to_str(self) -> &'static str {
        match self {
            ActorId::Player => "operator",
            ActorId::LlmAgent => "horizon",
        }
    }
}

/// Shared state across both the human player and the LLM agent
#[derive(Default)]
pub struct WorldState {
    pub compromised_hosts: Vec<String>,
    pub global_trace_heat: f32,
}

pub enum SessionEvent {
    SshConnect {
        user: String,
        host: String,
        port: u16,
        auth: SshAuth,
    },
    PopSession,
}

#[derive(Debug, Clone)]
pub enum SshAuth {
    Password(String),
    PrivateKey(String),
}

pub struct ClientSession {
    pub actor: ActorId,
    pub term: Option<Terminal>, // None = headless for LLM agent
    pub machine: &'static TargetNode,
    pub shell_stack: Vec<ShellSession>,
    pub event_tx: Sender<SessionEvent>,
    pub event_rx: Receiver<SessionEvent>,
}

impl ClientSession {
    pub fn username(&self) -> &str {
        self.actor.to_str()
    }
    pub fn new(actor: ActorId, node: &Node, headless: bool) -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        let mut client = Self {
            actor,
            term: if headless {
                None
            } else {
                Some(Terminal::new(
                    &format!("{}@{}:~# ", actor.to_str(), node.hostname()),
                    Palette::default(),
                ))
            },
            machine: node.machine,
            shell_stack: vec![],
            event_tx,
            event_rx,
        };

        client.push_session(node, actor.to_str());
        client
    }

    pub fn active_shell(&self) -> &ShellSession {
        self.shell_stack.last().unwrap() //never empty
    }
    pub fn active_shell_mut(&mut self) -> &mut ShellSession {
        self.shell_stack.last_mut().unwrap() //never empty
    }

    pub fn push_session(&mut self, node: &Node, username: &str) {
        let is_localhost = self.shell_stack.is_empty();
        self.shell_stack
            .push(ShellSession::new(node, self, username, is_localhost))
    }
    pub fn pop_session(&mut self) {
        if self.shell_stack.len() > 1 {
            // popping the last session would leave no active shell
            self.shell_stack.pop();
        }
    }

    /// Executes a command in this actor's currently active SSH hop and returns stdout/stderr
    pub fn exec_command(
        &mut self,
        cmd: &str,
        rt: &Runtime,
        nodes: &HashMap<Ipv4Addr, Node>,
    ) -> String {
        let mut combined_output = String::new();
        let result = rt.block_on(self.active_shell_mut().bash.exec(cmd));
        match result {
            Ok(out) => {
                for line in out.stdout.lines().chain(out.stderr.lines()) {
                    if let Some(term) = &mut self.term {
                        term.writeln_grid(line);
                    }
                    combined_output.push_str(line);
                    combined_output.push('\n');
                }
            }
            Err(err) => {
                let msg = format!("bash: {err}");
                if let Some(term) = &mut self.term {
                    term.writeln_grid(&msg);
                }
                combined_output.push_str(&msg);
            }
        }

        // Process SSH / exit transitions strictly for THIS actor
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                SessionEvent::SshConnect {
                    user,
                    host,
                    port,
                    auth,
                } => {
                    let Some(target) = crate::ip::find_target(&host) else {
                        continue;
                    };
                    let Some(node) = nodes.get(&target.ip) else {
                        continue;
                    };

                    let source_fs = self.active_shell().fs.clone();
                    match rt.block_on(authenticate(&source_fs, node, &user, port, auth)) {
                        Ok(()) => {
                            self.push_session(node, &user);
                            if let Some(term) = &mut self.term {
                                term.writeln_grid(&format!(
                                    "Connected to {} as {}.",
                                    node.hostname(),
                                    user
                                ));
                            }
                        }
                        Err(message) => {
                            if let Some(term) = &mut self.term {
                                term.writeln_grid(&message);
                            }
                            combined_output.push_str(&message);
                            combined_output.push('\n');
                        }
                    }
                }
                SessionEvent::PopSession => {
                    if self.shell_stack.len() > 1 {
                        if let Some(closed) = self.shell_stack.pop() {
                            if let Some(term) = &mut self.term {
                                term.writeln_grid(&format!(
                                    "Connection to {} closed.",
                                    closed.machine.hostname
                                ));
                            }
                        }
                    }
                }
            }
        }

        combined_output
    }
}

async fn authenticate(
    source_fs: &std::sync::Arc<bashkit::OverlayFs>,
    target: &Node,
    username: &str,
    port: u16,
    auth: SshAuth,
) -> Result<(), String> {
    if !target.is_online {
        return Err(format!(
            "ssh: connect to host {}: Host is down",
            target.hostname()
        ));
    }
    if port != 22 {
        return Err(format!(
            "ssh: connect to host {} port {}: Connection refused",
            target.hostname(),
            port
        ));
    }

    match auth {
        SshAuth::Password(password) => {
            let credentials = target
                .fs
                .read_file(Path::new("/etc/ssh/credentials"))
                .await
                .map_err(|_| format!("ssh: Permission denied (password) for {username}"))?;
            let credentials = String::from_utf8_lossy(&credentials);
            let valid = credentials.lines().any(|entry| {
                entry
                    .split_once(':')
                    .is_some_and(|(user, pass)| user == username && pass == password)
            });
            if valid {
                Ok(())
            } else {
                Err(format!("ssh: Permission denied (password) for {username}"))
            }
        }
        SshAuth::PrivateKey(key_path) => {
            let private_path = resolve_key_path(&key_path);
            let private_key = source_fs
                .read_file(&private_path)
                .await
                .map_err(|_| format!("ssh: Could not read private key '{}'", key_path))?;
            let private_key = String::from_utf8_lossy(&private_key);
            let Some(key_id) = simulated_key_id(&private_key, "SIMULATED-PRIVATE-KEY:") else {
                return Err("ssh: Invalid simulated private key format".to_string());
            };

            let authorized_path = PathBuf::from(format!("/root/.ssh/authorized_keys"));
            let authorized_keys = target
                .fs
                .read_file(&authorized_path)
                .await
                .map_err(|_| format!("ssh: Permission denied (publickey) for {username}"))?;
            let authorized_keys = String::from_utf8_lossy(&authorized_keys);
            let valid = authorized_keys
                .lines()
                .any(|line| simulated_key_id(line, "SIMULATED-PUBLIC-KEY:") == Some(key_id));
            if valid && username == "root" {
                Ok(())
            } else {
                Err(format!("ssh: Permission denied (publickey) for {username}"))
            }
        }
    }
}

fn resolve_key_path(path: &str) -> PathBuf {
    if path == "~" {
        PathBuf::from("/root")
    } else if let Some(rest) = path.strip_prefix("~/") {
        PathBuf::from("/root").join(rest)
    } else if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        PathBuf::from("/root").join(path)
    }
}

fn simulated_key_id<'a>(content: &'a str, prefix: &str) -> Option<&'a str> {
    content
        .lines()
        .find_map(|line| line.trim().strip_prefix(prefix))
        .map(str::trim)
        .filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exploits::exploit_db::DifficultyLevel;
    use crate::ip::TARGET_NODES;
    use crate::world_seed::WorldSeed;

    #[test]
    fn password_authentication_uses_target_virtual_credentials() {
        let rt = Runtime::new().unwrap();
        let seed = WorldSeed::generate(DifficultyLevel::Easy);
        let machine = &TARGET_NODES[0];
        let node = Node::new(machine, &rt, seed.key_for(machine));

        assert!(rt
            .block_on(authenticate(
                &node.fs,
                &node,
                "root",
                22,
                SshAuth::Password("toor".to_string()),
            ))
            .is_ok());
        assert!(rt
            .block_on(authenticate(
                &node.fs,
                &node,
                "root",
                22,
                SshAuth::Password("wrong".to_string()),
            ))
            .is_err());
    }

    #[test]
    fn private_key_authentication_requires_authorized_public_key() {
        let rt = Runtime::new().unwrap();
        let seed = WorldSeed::generate(DifficultyLevel::Easy);
        let source_machine = &TARGET_NODES[0];
        let target_machine = &TARGET_NODES[1];
        let source = Node::new(source_machine, &rt, seed.key_for(source_machine));
        let target = Node::new(target_machine, &rt, seed.key_for(target_machine));
        rt.block_on(target.fs.write_file(
            Path::new("/root/.ssh/authorized_keys"),
            seed.key_for(source_machine).public_key.as_bytes(),
        ))
        .unwrap();

        assert!(rt
            .block_on(authenticate(
                &source.fs,
                &target,
                "root",
                22,
                SshAuth::PrivateKey("~/.ssh/id_simulated".to_string()),
            ))
            .is_ok());

        rt.block_on(target.fs.write_file(
            Path::new("/root/.ssh/authorized_keys"),
            b"SIMULATED-PUBLIC-KEY:not-the-client-key\n",
        ))
        .unwrap();
        assert!(rt
            .block_on(authenticate(
                &source.fs,
                &target,
                "root",
                22,
                SshAuth::PrivateKey("~/.ssh/id_simulated".to_string()),
            ))
            .is_err());
    }
}
