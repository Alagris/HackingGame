use crate::ip::{find_target, whois_record, TargetNode};
use crate::node::Node;
use crate::session::{ClientSession, SessionEvent, SshAuth};
use bashkit::{async_trait, Bash, Builtin, BuiltinContext, ExecResult, OverlayFs};
use std::sync::mpsc::Sender;
use std::sync::Arc;

/// Native-style `ssh` builtin supporting `ssh host`, `ssh user@host`, and `ssh -p 2222 user@host`
struct SshBuiltin {
    tx: Sender<SessionEvent>,
}

#[async_trait]
impl Builtin for SshBuiltin {
    async fn execute(&self, ctx: BuiltinContext<'_>) -> bashkit::Result<ExecResult> {
        let mut user = "root".to_string();
        let mut port: u16 = 22;
        let mut destination: Option<String> = None;
        let mut password: Option<String> = None;
        let mut private_key: Option<String> = None;

        let mut args = ctx.args.iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-p" => {
                    let Some(p) = args.next() else {
                        return Ok(ExecResult::err(
                            "ssh: option requires an argument -- 'p'\n",
                            255,
                        ));
                    };
                    let Ok(parsed_port) = p.parse() else {
                        return Ok(ExecResult::err("ssh: invalid port\n", 255));
                    };
                    port = parsed_port;
                }
                "-P" | "--password" => {
                    let Some(value) = args.next() else {
                        return Ok(ExecResult::err("ssh: option requires a password\n", 255));
                    };
                    password = Some(value.clone());
                }
                "-i" | "-o" | "-l" => {
                    // Consume common OpenSSH flag values so LLMs passing `-o StrictHostKeyChecking=no` don't fail
                    if arg == "-l" {
                        if let Some(u) = args.next() {
                            user = u.clone();
                        }
                    } else if arg == "-i" {
                        let Some(path) = args.next() else {
                            return Ok(ExecResult::err(
                                "ssh: option requires an identity file\n",
                                255,
                            ));
                        };
                        private_key = Some(path.clone());
                    } else {
                        let _ = args.next();
                    }
                }
                flag if flag.starts_with('-') => {
                    // Ignore benign single flags like `-v`, `-T`, `-N`
                }
                dest => {
                    destination = Some(dest.to_string());
                    break;
                }
            }
        }

        let Some(dest) = destination else {
            return Ok(ExecResult::err(
                "usage: ssh [-p port] [user@]hostname\n",
                255,
            ));
        };

        // Parse optional `user@` prefix
        let host_query = if let Some((u, h)) = dest.split_once('@') {
            user = u.to_string();
            h
        } else {
            dest.as_str()
        };

        // Validate against your known TARGET_NODES (supports both hostname and IPv4)
        let Some(target) = find_target(host_query) else {
            return Ok(ExecResult::err(
                format!(
                    "ssh: Could not resolve hostname {host_query}: Name or service not known\n"
                ),
                255,
            ));
        };

        let auth = match (password, private_key) {
            (Some(password), None) => SshAuth::Password(password),
            (None, Some(path)) => SshAuth::PrivateKey(path),
            (None, None) => {
                return Ok(ExecResult::err(
                    "ssh: authentication required; use -P password or -i private-key\n",
                    255,
                ));
            }
            (Some(_), Some(_)) => {
                return Ok(ExecResult::err(
                    "ssh: choose password or public-key authentication, not both\n",
                    255,
                ));
            }
        };

        if self
            .tx
            .send(SessionEvent::SshConnect {
                user,
                host: target.hostname.to_string(),
                port,
                auth,
            })
            .is_err()
        {
            return Ok(ExecResult::err(
                "ssh: client session is no longer available\n",
                255,
            ));
        }

        Ok(ExecResult::ok(""))
    }
}

struct WhoisBuiltin;

#[async_trait]
impl Builtin for WhoisBuiltin {
    async fn execute(&self, ctx: BuiltinContext<'_>) -> bashkit::Result<ExecResult> {
        let Some(target) = ctx.args.first() else {
            return Ok(ExecResult::err("whois: usage: whois hostname\n", 1));
        };
        let output =
            whois_record(target).unwrap_or_else(|| format!("No WHOIS record found for '{target}'"));
        Ok(ExecResult::ok(format!("{output}\n")))
    }
}

/// Overrides `exit` / `logout` so popping an SSH hop behaves identically to OpenSSH
struct ExitBuiltin {
    tx: Sender<SessionEvent>,
    is_localhost: bool,
}

#[async_trait]
impl Builtin for ExitBuiltin {
    async fn execute(&self, _ctx: BuiltinContext<'_>) -> bashkit::Result<ExecResult> {
        if self.is_localhost {
            return Ok(ExecResult::err(
                "logout: cannot exit root local console\n",
                1,
            ));
        }
        let _ = self.tx.send(SessionEvent::PopSession);
        Ok(ExecResult::ok("logout\n"))
    }
}

pub struct ShellSession {
    pub bash: Bash,
    // this may be different from the machine in ClientSession if this is an SSH hop
    pub machine: &'static TargetNode,
    pub fs: Arc<OverlayFs>,
}

fn new_bash(node: &Node, client: &ClientSession, username: &str, is_localhost: bool) -> Bash {
    Bash::builder()
        .hostname(node.hostname())
        .username(username)
        .fs(node.fs.clone())
        .builtin(
            "ssh",
            Box::new(SshBuiltin {
                tx: client.event_tx.clone(),
            }),
        )
        .builtin("whois", Box::new(WhoisBuiltin))
        .builtin(
            "exit",
            Box::new(ExitBuiltin {
                tx: client.event_tx.clone(),
                is_localhost,
            }),
        )
        .builtin(
            "logout",
            Box::new(ExitBuiltin {
                tx: client.event_tx.clone(),
                is_localhost,
            }),
        )
        .build()
}
impl ShellSession {
    pub fn new(node: &Node, client: &ClientSession, username: &str, is_localhost: bool) -> Self {
        let bash = new_bash(node, client, username, is_localhost);
        Self {
            bash,
            machine: node.machine,
            fs: node.fs.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exploits::exploit_db::DifficultyLevel;
    use crate::ip::TARGET_NODES;
    use crate::session::ActorId;
    use crate::world_seed::WorldSeed;
    use std::collections::HashMap;
    use std::net::Ipv4Addr;
    use tokio::runtime::Runtime;

    #[test]
    fn whois_builtin_prints_the_target_record_from_bash() {
        let rt = Runtime::new().unwrap();
        let machine = &TARGET_NODES[0];
        let seed = WorldSeed::generate(DifficultyLevel::Easy);
        let node = Node::new(machine, &rt, seed.key_for(machine));
        let nodes: HashMap<Ipv4Addr, Node> = [(machine.ip, node)].into();
        let mut client = ClientSession::new(ActorId::Player, nodes.get(&machine.ip).unwrap(), true);

        let output = client.exec_command(&format!("whois {}", machine.hostname), &rt, &nodes);

        assert!(output.contains(machine.hostname));
        assert!(output.contains(machine.organization));
        assert!(output.contains(machine.description));
    }

    #[test]
    fn simulated_shell_accepts_compound_commands_and_pipelines() {
        let rt = Runtime::new().unwrap();
        let machine = &TARGET_NODES[0];
        let seed = WorldSeed::generate(DifficultyLevel::Easy);
        let node = Node::new(machine, &rt, seed.key_for(machine));
        let nodes: HashMap<Ipv4Addr, Node> = [(machine.ip, node)].into();
        let mut client =
            ClientSession::new(ActorId::LlmAgent, nodes.get(&machine.ip).unwrap(), true);

        let output = client.exec_command("echo simulated | wc -l", &rt, &nodes);

        assert_eq!(output.trim(), "1");
    }
}
