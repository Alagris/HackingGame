use crate::ai::{
    execute_virtual_fs_tool, AgentEvent, GameToolCall, OllamaHarness, ToolResult, DEFAULT_MODEL,
};
use crate::exploits::exploit_db::apply_random_exploit;
use crate::ip;
use crate::main_menu::{GameChoice, MainMenu, Opponent};
use crate::node::Node;
use crate::session::{ActorId, ClientSession};
use crate::world_map::CyberWorldMap;
use crate::world_seed::WorldSeed;
use egui::{
    CentralPanel, CollapsingHeader, Color32, CornerRadius, FontId, Panel, RichText, ScrollArea,
    Sense, Shape, Stroke, Vec2,
};
use std::collections::{HashMap, VecDeque};
use std::net::Ipv4Addr;
use std::time::Duration;
use tokio::runtime::Runtime;

const MAX_WORLD_EVENTS: usize = 100;
const MAX_AGENT_BUBBLES: usize = 80;

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    WorldMap,
    Terminal,
}

struct WorldEvent {
    message: String,
    machine: Option<String>,
}

struct AgentBubble {
    id: u64,
    agent: &'static str,
    machine: String,
    kind: String,
    text: String,
}

pub struct GameWindow {
    rt: Runtime,
    world_seed: Option<WorldSeed>,
    opponent: Option<Opponent>,
    main_menu: MainMenu,
    client: Option<ClientSession>,
    view: View,
    world_map: CyberWorldMap,
    expanded_node: Option<Ipv4Addr>,
    nodes: HashMap<Ipv4Addr, Node>,
    ai_harness: Option<OllamaHarness>,
    ai_client: Option<ClientSession>,
    ollama_status: String,
    horizon_busy: bool,
    developer_mode: bool,
    world_events: VecDeque<WorldEvent>,
    agent_bubbles: VecDeque<AgentBubble>,
}

impl GameWindow {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            rt: Runtime::new().expect("Failed to create Tokio runtime"),
            world_seed: None,
            opponent: None,
            main_menu: MainMenu::default(),
            client: None,
            view: View::WorldMap,
            world_map: CyberWorldMap::default(),
            expanded_node: None,
            nodes: HashMap::new(),
            ai_harness: None,
            ai_client: None,
            ollama_status: "Horizon is not active".to_string(),
            horizon_busy: false,
            developer_mode: false,
            world_events: VecDeque::new(),
            agent_bubbles: VecDeque::new(),
        }
    }

    fn start_game(&mut self, choice: GameChoice) {
        let mut world_seed = WorldSeed::generate(choice.difficulty);
        let mut nodes = ip::TARGET_NODES
            .iter()
            .map(|node| (node.ip, Node::new(node, &self.rt, world_seed.key_for(node))))
            .collect::<HashMap<_, _>>();
        debug_assert_eq!(
            nodes.len(),
            ip::TARGET_NODES.len(),
            "Duplicate IP addresses found in TARGET_NODES"
        );

        let mut rng = rand::rng();
        for link in world_seed.node_adjacency_list.clone() {
            if let Some(node) = nodes.get_mut(&link.to.ip) {
                apply_random_exploit(node, &mut world_seed, link.difficulty, &mut rng);
            }
        }

        self.world_events.clear();
        self.agent_bubbles.clear();
        self.nodes = nodes;
        self.world_seed = Some(world_seed);
        self.opponent = Some(choice.opponent);
        self.client = None;
        self.ai_client = if choice.opponent == Opponent::Horizon {
            ip::TARGET_NODES
                .iter()
                .find(|machine| machine.category == ip::NodeCategory::AiLab)
                .and_then(|machine| self.nodes.get(&machine.ip))
                .map(|node| ClientSession::new(ActorId::LlmAgent, node, true))
        } else {
            None
        };
        self.ai_harness = if choice.opponent == Opponent::Horizon {
            let harness = OllamaHarness::start();
            if let Err(error) = harness.ensure_available() {
                self.push_world_event(error, None);
            }
            Some(harness)
        } else {
            None
        };
        self.ollama_status = if choice.opponent == Opponent::Horizon {
            format!("Starting local Ollama · {DEFAULT_MODEL}")
        } else {
            "Horizon is not active".to_string()
        };
        self.horizon_busy = false;
        self.push_world_event(
            format!(
                "New {:?} world started against {:?}.",
                choice.difficulty, choice.opponent
            ),
            None,
        );
        self.expanded_node = None;
        self.view = View::WorldMap;
    }

    fn push_world_event(&mut self, message: String, machine: Option<String>) {
        self.world_events.push_back(WorldEvent { message, machine });
        while self.world_events.len() > MAX_WORLD_EVENTS {
            self.world_events.pop_front();
        }
    }

    fn push_agent_bubble(&mut self, bubble: AgentBubble) {
        self.agent_bubbles.push_back(bubble);
        while self.agent_bubbles.len() > MAX_AGENT_BUBBLES {
            self.agent_bubbles.pop_front();
        }
    }

    fn world_state_summary(&self) -> String {
        let mut lines = vec!["Known simulated nodes:".to_string()];
        for machine in ip::TARGET_NODES {
            let online = self
                .nodes
                .get(&machine.ip)
                .is_some_and(|node| node.is_online);
            let vulnerabilities = self
                .world_seed
                .as_ref()
                .and_then(|seed| seed.vulnerabilities_by_node.get(&machine.ip))
                .map(|items| items.join(", "))
                .unwrap_or_else(|| "none known".to_string());
            lines.push(format!(
                "- {} ({}) | {} | {} | security tier {:?} | {} | seeded exploits: {}",
                machine.hostname,
                machine.ip,
                machine.city,
                machine.organization,
                machine.security,
                if online { "online" } else { "offline" },
                vulnerabilities
            ));
        }
        lines.push("Simulated links (source -> destination, difficulty):".to_string());
        if let Some(seed) = &self.world_seed {
            for link in &seed.node_adjacency_list {
                lines.push(format!(
                    "- {} -> {} ({:?})",
                    link.from.hostname, link.to.hostname, link.difficulty
                ));
            }
        }
        lines.join("\n")
    }

    fn poll_agent_events(&mut self) {
        let events = self
            .ai_harness
            .as_ref()
            .map(OllamaHarness::drain_events)
            .unwrap_or_default();
        for event in events {
            match event {
                AgentEvent::Status { message, ready: _ } => {
                    self.ollama_status = message.clone();
                    self.push_world_event(message, None);
                }
                AgentEvent::TurnStarted => {
                    self.horizon_busy = true;
                    self.push_world_event("Horizon started an agent turn.".to_string(), None);
                }
                AgentEvent::TurnFinished => {
                    self.horizon_busy = false;
                    self.push_world_event("Horizon finished its agent turn.".to_string(), None);
                }
                AgentEvent::BubbleStarted {
                    id,
                    agent,
                    machine,
                    kind,
                } => self.push_agent_bubble(AgentBubble {
                    id,
                    agent,
                    machine,
                    kind,
                    text: String::new(),
                }),
                AgentEvent::BubbleChunk { id, text } => {
                    if let Some(bubble) = self.agent_bubbles.iter_mut().find(|item| item.id == id) {
                        bubble.text.push_str(&text);
                    }
                }
                AgentEvent::BubbleFinished { .. } => {}
                AgentEvent::ToolRequest {
                    tool,
                    machine,
                    reply,
                } => {
                    let result = if let Some(client) = self.ai_client.as_mut() {
                        let output = match &tool {
                            GameToolCall::Bash { command } => {
                                client.exec_command(command, &self.rt, &self.nodes)
                            }
                            _ => {
                                let fs = client.active_shell().fs.clone();
                                execute_virtual_fs_tool(&tool, &fs, &self.rt)
                                    .unwrap_or_else(|error| error)
                            }
                        };
                        let active_machine = client.active_shell().machine.hostname.to_string();
                        ToolResult {
                            output,
                            machine: active_machine,
                        }
                    } else {
                        ToolResult {
                            output: "Horizon has no active in-game shell.".to_string(),
                            machine,
                        }
                    };
                    self.push_world_event(
                        format!("Horizon used {}: {}", tool.name(), tool.description()),
                        Some(result.machine.clone()),
                    );
                    let _ = reply.send(result);
                }
            }
        }
    }

    fn show_activity_panel(&mut self, ui: &mut egui::Ui) {
        Panel::right("activity_panel")
            .size_range(260.0..=420.0)
            .show(ui, |ui| {
                ui.heading("World Events");
                if self.opponent == Some(Opponent::Horizon) {
                    ui.label(RichText::new(&self.ollama_status).small().weak());
                    ui.add_enabled_ui(!self.horizon_busy, |ui| {
                        if ui.button("Run Horizon turn").clicked() {
                            let machine = self
                                .ai_client
                                .as_ref()
                                .map(|client| client.active_shell().machine.hostname.to_string());
                            if let (Some(harness), Some(machine)) = (&self.ai_harness, machine) {
                                match harness.run_turn(machine, self.world_state_summary()) {
                                    Ok(()) => self.horizon_busy = true,
                                    Err(error) => {
                                        self.ollama_status = error.clone();
                                        self.push_world_event(error, None);
                                    }
                                }
                            }
                        }
                    });
                }
                ui.checkbox(&mut self.developer_mode, "Developer mode");
                ui.separator();

                ScrollArea::vertical()
                    .id_salt("world_events_scroll")
                    .max_height(240.0)
                    .show(ui, |ui| {
                        for event in self.world_events.iter().rev() {
                            ui.group(|ui| {
                                ui.label(&event.message);
                                if let Some(machine) = &event.machine {
                                    ui.small(RichText::new(machine).weak());
                                }
                            });
                        }
                    });

                if self.developer_mode {
                    ui.separator();
                    ui.heading("Agent Activity");
                    ScrollArea::vertical()
                        .id_salt("agent_activity_scroll")
                        .show(ui, |ui| {
                            for bubble in self.agent_bubbles.iter().rev() {
                                ui.group(|ui| {
                                    CollapsingHeader::new(&bubble.kind)
                                        .id_salt(bubble.id)
                                        .default_open(true)
                                        .show(ui, |ui| {
                                            ui.small(
                                                RichText::new(format!(
                                                    "{}  ·  {}",
                                                    bubble.agent, bubble.machine
                                                ))
                                                .weak(),
                                            );
                                            ui.label(RichText::new(&bubble.text).monospace());
                                        });
                                });
                            }
                        });
                }
            });
    }

    fn icon_button(ui: &mut egui::Ui, globe: bool, selected: bool, tooltip: &str) -> bool {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(38.0, 34.0), Sense::click());
        let painter = ui.painter_at(rect);
        let background = if selected {
            Color32::from_rgb(27, 55, 66)
        } else if response.hovered() {
            Color32::from_rgb(23, 35, 44)
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(rect, CornerRadius::same(4), background);

        let icon_color = if selected {
            Color32::from_rgb(105, 235, 190)
        } else {
            Color32::from_rgb(180, 205, 215)
        };
        let center = rect.center();
        if globe {
            let radius = 10.0;
            painter.circle_stroke(center, radius, Stroke::new(1.5, icon_color));
            painter.line_segment(
                [
                    egui::pos2(center.x - radius + 1.0, center.y),
                    egui::pos2(center.x + radius - 1.0, center.y),
                ],
                Stroke::new(1.0, icon_color),
            );
            for vertical_radius in [4.5, 8.0] {
                let points = (0..=24)
                    .map(|step| {
                        let angle = step as f32 / 24.0 * std::f32::consts::TAU;
                        egui::pos2(
                            center.x + vertical_radius * angle.cos(),
                            center.y + radius * angle.sin(),
                        )
                    })
                    .collect();
                painter.add(Shape::line(points, Stroke::new(0.9, icon_color)));
            }
        } else {
            let screen = egui::Rect::from_center_size(center, Vec2::new(22.0, 17.0));
            painter.rect_stroke(
                screen,
                CornerRadius::same(2),
                Stroke::new(1.4, icon_color),
                egui::StrokeKind::Inside,
            );
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                ">_",
                FontId::monospace(11.0),
                icon_color,
            );
        }
        response.on_hover_text(tooltip).clicked()
    }
}

impl eframe::App for GameWindow {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.world_seed.is_none() {
            if let Some(choice) = self.main_menu.ui(ui) {
                self.start_game(choice);
            }
            return;
        }

        self.poll_agent_events();
        if self.ai_harness.is_some() && self.horizon_busy {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }

        Panel::top("header").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Singularity Horizon");
                if let Some(opponent) = self.opponent {
                    ui.label(RichText::new(format!("vs {opponent:?}")).small().weak());
                }
                ui.separator();
                if Self::icon_button(ui, true, self.view == View::WorldMap, "Show world map") {
                    self.view = View::WorldMap;
                }
                let terminal_clicked = ui
                    .add_enabled_ui(self.client.is_some(), |ui| {
                        Self::icon_button(ui, false, self.view == View::Terminal, "Show terminal")
                    })
                    .inner;
                if terminal_clicked {
                    self.view = View::Terminal;
                }
            });
        });

        let mut connect_to = None;
        let mut power_events = Vec::new();
        Panel::left("left_sidebar")
            .size_range(220.0..=300.0)
            .show(ui, |ui| {
                ui.heading("Available Nodes");
                ui.separator();

                ScrollArea::vertical().show(ui, |ui| {
                    for node in self.nodes.values_mut() {
                        let is_expanded = self.expanded_node == Some(node.ip());
                        ui.horizontal(|ui| {
                            let (status, color) = if node.is_online {
                                ("ONLINE", Color32::from_rgb(80, 230, 120))
                            } else {
                                ("OFFLINE", Color32::from_rgb(145, 150, 155))
                            };
                            ui.label(RichText::new(status).small().strong().color(color));
                            let arrow = if is_expanded { "▼" } else { "▶" };
                            if ui
                                .selectable_label(
                                    is_expanded,
                                    format!("{arrow} {}", node.hostname()),
                                )
                                .clicked()
                            {
                                self.expanded_node =
                                    if is_expanded { None } else { Some(node.ip()) };
                            }
                        });

                        if is_expanded {
                            ui.indent(node.hostname(), |ui| {
                                ui.label(
                                    RichText::new(format!("{} • {}", node.ip(), node.city()))
                                        .small()
                                        .weak(),
                                );
                                if ui
                                    .add_enabled(node.is_online, egui::Button::new("Connect"))
                                    .clicked()
                                {
                                    connect_to = Some(node.ip());
                                }
                                let button = if node.is_online {
                                    "Shut Down"
                                } else {
                                    "Boot Up"
                                };
                                if ui.button(button).clicked() {
                                    if node.is_online {
                                        node.shut_down();
                                    } else {
                                        node.boot_up();
                                    }
                                    power_events.push(format!(
                                        "{} is now {}.",
                                        node.hostname(),
                                        if node.is_online { "online" } else { "offline" }
                                    ));
                                }
                            });
                        }
                        ui.add_space(3.0);
                    }
                });
            });

        for event in power_events {
            self.push_world_event(event, None);
        }

        self.show_activity_panel(ui);

        let online_nodes = self
            .nodes
            .iter()
            .map(|(ip, node)| (*ip, node.is_online))
            .collect::<HashMap<_, _>>();
        let selected_hostname = self
            .expanded_node
            .and_then(|ip| ip::TARGET_NODES.iter().find(|node| node.ip == ip))
            .map(|node| node.hostname);
        self.world_map.selected_hostname = selected_hostname;

        let mut clicked_map_node = None;
        let mut submitted_command = None;
        let links = &self.world_seed.as_ref().unwrap().node_adjacency_list;
        CentralPanel::default().show(ui, |ui| match self.view {
            View::WorldMap => {
                clicked_map_node = self.world_map.ui(ui, &online_nodes, links);
            }
            View::Terminal => {
                if let Some(client) = self.client.as_mut() {
                    ui.heading(format!(
                        "{}@{}",
                        client.username(),
                        client.active_shell().machine.hostname
                    ));
                    ui.separator();
                    if let Some(term) = client.term.as_mut() {
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(15, 18, 25))
                            .inner_margin(8.0)
                            .corner_radius(4.0)
                            .show(ui, |ui| {
                                ui.set_min_size(ui.available_size());
                                submitted_command = term.show(ui);
                            });
                    }
                } else {
                    ui.label("Connect to a node from the world map to open a terminal.");
                }
            }
        });

        if let Some(node) = clicked_map_node {
            self.expanded_node = Some(node.ip);
        }
        if let Some(ip) = connect_to {
            if let Some(node) = self.nodes.get(&ip) {
                let hostname = node.hostname().to_string();
                self.client = Some(ClientSession::new(ActorId::Player, node, false));
                self.view = View::Terminal;
                self.push_world_event(format!("Connected to {hostname}."), Some(hostname));
            }
        }
        if let (Some(command), Some(client)) = (submitted_command, self.client.as_mut()) {
            client.exec_command(&command, &self.rt, &self.nodes);
        }

        Panel::bottom("footer").show(ui, |ui| {
            ui.label(
                "Select a node on the map or in the sidebar, then connect to open its terminal.",
            );
        });
    }
}
