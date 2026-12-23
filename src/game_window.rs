use crate::exploits::exploit_db::apply_random_exploit;
use crate::ip;
use crate::main_menu::{GameChoice, MainMenu, Opponent};
use crate::node::Node;
use crate::session::{ActorId, ClientSession};
use crate::world_map::CyberWorldMap;
use crate::world_seed::WorldSeed;
use egui::{
    CentralPanel, Color32, CornerRadius, FontId, Panel, RichText, ScrollArea, Sense, Shape, Stroke,
    Vec2,
};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use tokio::runtime::Runtime;

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    WorldMap,
    Terminal,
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

        self.nodes = nodes;
        self.world_seed = Some(world_seed);
        self.opponent = Some(choice.opponent);
        self.client = None;
        self.expanded_node = None;
        self.view = View::WorldMap;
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
                                }
                            });
                        }
                        ui.add_space(3.0);
                    }
                });
            });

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
                self.client = Some(ClientSession::new(ActorId::Player, node, false));
                self.view = View::Terminal;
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
