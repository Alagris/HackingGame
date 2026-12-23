use crate::exploits::exploit_db::DifficultyLevel;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Shape, Stroke, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opponent {
    Botnet,
    Horizon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameChoice {
    pub opponent: Opponent,
    pub difficulty: DifficultyLevel,
}

pub struct MainMenu {
    opponent: Opponent,
    difficulty: DifficultyLevel,
}

impl Default for MainMenu {
    fn default() -> Self {
        Self {
            opponent: Opponent::Botnet,
            difficulty: DifficultyLevel::Medium,
        }
    }
}

impl MainMenu {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<GameChoice> {
        let size = ui.available_size();
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let time = ui.input(|input| input.time);
        let pointer = ui
            .input(|input| input.pointer.hover_pos())
            .unwrap_or(rect.center());
        ui.request_repaint();

        let painter = ui.painter_at(rect);
        self.paint_background(&painter, rect, pointer, time);

        painter.text(
            pos2(rect.center().x, rect.top() + rect.height() * 0.095),
            Align2::CENTER_CENTER,
            "SINGULARITY HORIZON",
            FontId::monospace(28.0),
            Color32::from_rgb(205, 239, 248),
        );
        painter.text(
            pos2(rect.center().x, rect.top() + rect.height() * 0.155),
            Align2::CENTER_CENTER,
            "SELECT YOUR ADVERSARY",
            FontId::monospace(12.0),
            Color32::from_rgb(87, 181, 190),
        );

        let card_width = (rect.width() * 0.33).clamp(200.0, 390.0);
        let card_height = (rect.height() * 0.31).clamp(165.0, 235.0);
        let card_y = rect.top() + rect.height() * 0.265;
        let botnet_rect = Rect::from_center_size(
            pos2(
                rect.left() + rect.width() * 0.27,
                card_y + card_height * 0.5,
            ),
            vec2(card_width, card_height),
        );
        let horizon_rect = Rect::from_center_size(
            pos2(
                rect.left() + rect.width() * 0.73,
                card_y + card_height * 0.5,
            ),
            vec2(card_width, card_height),
        );

        let botnet_response = ui.interact(botnet_rect, ui.id().with("botnet-card"), Sense::click());
        let horizon_response =
            ui.interact(horizon_rect, ui.id().with("horizon-card"), Sense::click());
        if botnet_response.clicked() {
            self.opponent = Opponent::Botnet;
        }
        if horizon_response.clicked() {
            self.opponent = Opponent::Horizon;
        }
        let hovered_opponent = if botnet_response.hovered() {
            Some(Opponent::Botnet)
        } else if horizon_response.hovered() {
            Some(Opponent::Horizon)
        } else {
            None
        };

        self.paint_opponent_card(
            &painter,
            botnet_rect,
            "BOTNET",
            "PRE-PROGRAMMED ADVERSARY",
            "TACTICAL / LIGHTWEIGHT / LOCAL",
            self.opponent == Opponent::Botnet,
            botnet_response.hovered(),
            Color32::from_rgb(54, 242, 180),
        );
        self.paint_opponent_card(
            &painter,
            horizon_rect,
            "HORIZON",
            "LARGE INTELLIGENT MODEL",
            "ADAPTIVE / HIGH COMPUTE",
            self.opponent == Opponent::Horizon,
            horizon_response.hovered(),
            Color32::from_rgb(190, 92, 255),
        );

        let explanation = match hovered_opponent {
            Some(Opponent::Botnet) => {
                "Play against pre-programmed AI. Works on low-end devices."
            }
            Some(Opponent::Horizon) => {
                "Play against a large intelligent model. Requires a good GPU (free local model) or an API key (incurs cloud costs)"
            }
            None => "Choose an adversary, then set the difficulty.",
        };
        let explanation_width = (rect.width() * 0.7).min(680.0);
        let explanation_rect = Rect::from_center_size(
            pos2(rect.center().x, rect.top() + rect.height() * 0.665),
            vec2(explanation_width, 44.0),
        );
        painter.rect_filled(
            explanation_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(5, 15, 23, 205),
        );
        painter.rect_stroke(
            explanation_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(65, 155, 170, 140)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            explanation_rect.center(),
            Align2::CENTER_CENTER,
            explanation,
            FontId::proportional(13.0),
            Color32::from_rgb(190, 216, 225),
        );

        painter.text(
            pos2(rect.center().x, rect.top() + rect.height() * 0.765),
            Align2::CENTER_CENTER,
            "DIFFICULTY",
            FontId::monospace(11.0),
            Color32::from_rgb(100, 177, 190),
        );
        let difficulty_y = rect.top() + rect.height() * 0.815;
        let difficulty_width = 78.0;
        let gap = 9.0;
        let total_width = difficulty_width * 3.0 + gap * 2.0;
        let difficulty_rects = [
            Rect::from_min_size(
                pos2(rect.center().x - total_width * 0.5, difficulty_y),
                vec2(difficulty_width, 31.0),
            ),
            Rect::from_min_size(
                pos2(rect.center().x - difficulty_width * 0.5, difficulty_y),
                vec2(difficulty_width, 31.0),
            ),
            Rect::from_min_size(
                pos2(
                    rect.center().x + total_width * 0.5 - difficulty_width,
                    difficulty_y,
                ),
                vec2(difficulty_width, 31.0),
            ),
        ];
        let difficulties = [
            DifficultyLevel::Easy,
            DifficultyLevel::Medium,
            DifficultyLevel::Hard,
        ];
        for (index, (difficulty, button_rect)) in
            difficulties.iter().zip(difficulty_rects).enumerate()
        {
            let response = ui.interact(
                button_rect,
                ui.id().with(("difficulty", index)),
                Sense::click(),
            );
            if response.clicked() {
                self.difficulty = *difficulty;
            }
            let selected = self.difficulty == *difficulty;
            let color = if selected {
                Color32::from_rgb(47, 125, 139)
            } else if response.hovered() {
                Color32::from_rgb(32, 63, 75)
            } else {
                Color32::from_rgb(13, 30, 40)
            };
            painter.rect_filled(button_rect, CornerRadius::same(4), color);
            painter.rect_stroke(
                button_rect,
                CornerRadius::same(4),
                Stroke::new(
                    1.0,
                    if selected {
                        Color32::from_rgb(98, 231, 210)
                    } else {
                        Color32::from_rgb(44, 91, 105)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            painter.text(
                button_rect.center(),
                Align2::CENTER_CENTER,
                format!("{difficulty:?}"),
                FontId::monospace(11.0),
                Color32::from_rgb(220, 237, 241),
            );
        }

        let start_rect = Rect::from_center_size(
            pos2(rect.center().x, rect.top() + rect.height() * 0.92),
            vec2(174.0, 42.0),
        );
        let start_response = ui.interact(start_rect, ui.id().with("start-game"), Sense::click());
        painter.rect_filled(
            start_rect,
            CornerRadius::same(5),
            if start_response.hovered() {
                Color32::from_rgb(28, 143, 126)
            } else {
                Color32::from_rgb(20, 96, 93)
            },
        );
        painter.rect_stroke(
            start_rect,
            CornerRadius::same(5),
            Stroke::new(1.0, Color32::from_rgb(95, 247, 213)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            start_rect.center(),
            Align2::CENTER_CENTER,
            "INITIALIZE",
            FontId::monospace(13.0),
            Color32::WHITE,
        );

        start_response.clicked().then_some(GameChoice {
            opponent: self.opponent,
            difficulty: self.difficulty,
        })
    }

    fn paint_background(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        pointer: egui::Pos2,
        time: f64,
    ) {
        let side_mix = ((pointer.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let center_mix = (1.0 - (side_mix - 0.5).abs() * 2.0).clamp(0.0, 1.0);
        let intensity = 0.35 + side_mix * 0.6 + center_mix * 0.2;
        let motion = intensity;
        let left_accent = Color32::from_rgb(7, 85, 100);
        let right_accent = Color32::from_rgb(83, 24, 108);
        let accent = mix_color(left_accent, right_accent, side_mix);
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(3, 8, 15));

        for band in 0..28 {
            let x = rect.left() + rect.width() * band as f32 / 28.0;
            let next_x = rect.left() + rect.width() * (band + 1) as f32 / 28.0 + 1.0;
            let amount = (0.06 + intensity * 0.12)
                * ((band as f32 * 0.34 + time as f32 * 0.25).sin() * 0.5 + 0.5);
            let color = mix_color(Color32::from_rgb(5, 13, 24), accent, amount);
            painter.rect_filled(
                Rect::from_min_max(pos2(x, rect.top()), pos2(next_x, rect.bottom())),
                CornerRadius::ZERO,
                color,
            );
        }

        let glow_center = pos2(
            pointer.x.clamp(rect.left(), rect.right()),
            rect.top() + rect.height() * 0.46 + (time as f32 * 0.4).sin() * 12.0,
        );
        for ring in (1..=12).rev() {
            let radius = ring as f32 * (22.0 + 14.0 * motion);
            let alpha = ((13 - ring) as f32 * motion * 1.7).clamp(0.0, 25.0) as u8;
            painter.circle_filled(
                glow_center,
                radius,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha),
            );
        }

        for graph in 0..10 {
            let base_y = rect.top() + rect.height() * (0.25 + graph as f32 * 0.065);
            let noise_time = time * 2.8;
            let noise_tick = noise_time.floor() as u64;
            let noise_fraction = noise_time.fract() as f32;
            let points = (0..=48)
                .map(|step| {
                    let x = rect.left() + rect.width() * step as f32 / 48.0;
                    let phase = time as f32 * motion + graph as f32 * 1.37;
                    let wave =
                        (x * 0.009 + phase).sin() * 16.0 + (x * 0.021 - phase * 0.63).cos() * 7.0;
                    let noise_start = graph_noise(graph, step, noise_tick);
                    let noise_end = graph_noise(graph, step, noise_tick + 1);
                    let noise = (noise_start + (noise_end - noise_start) * noise_fraction)
                        * 4.5
                        * intensity;
                    let pull = ((x - pointer.x) / rect.width().max(1.0)).abs();
                    let interaction = (1.0 - pull).max(0.0) * (pointer.y - rect.center().y) * 0.12;
                    pos2(x, base_y + wave * motion + interaction + noise)
                })
                .collect::<Vec<_>>();
            let alpha = (23.0 + intensity * 52.0) as u8;
            painter.add(Shape::line(
                points,
                Stroke::new(
                    if graph % 3 == 0 { 1.2 } else { 0.7 },
                    Color32::from_rgba_unmultiplied(
                        accent.r().saturating_add(35),
                        accent.g().saturating_add(45),
                        accent.b().saturating_add(40),
                        alpha,
                    ),
                ),
            ));
        }

        let tick = (time * 9.0) as u64;
        for cell in 0..64_u64 {
            let hash = cell
                .wrapping_mul(0x9E37_79B9)
                .wrapping_add(tick.wrapping_mul(0x85EB_CA6B));
            if hash % 5 != 0 {
                continue;
            }
            let x = rect.left() + (hash % 10_000) as f32 / 10_000.0 * rect.width();
            let y = rect.top() + ((hash >> 12) % 10_000) as f32 / 10_000.0 * rect.height();
            let width = 2.0 + (hash % 9) as f32;
            let height = 2.0 + ((hash >> 8) % 5) as f32;
            let alpha = (20.0 + intensity * 75.0) as u8;
            painter.rect_filled(
                Rect::from_min_size(pos2(x, y), vec2(width, height)),
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(120, 236, 224, alpha),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_opponent_card(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        title: &str,
        subtitle: &str,
        footer: &str,
        selected: bool,
        hovered: bool,
        accent: Color32,
    ) {
        let fill = if selected {
            Color32::from_rgba_unmultiplied(8, 25, 34, 238)
        } else {
            Color32::from_rgba_unmultiplied(5, 15, 24, 218)
        };
        painter.rect_filled(rect, CornerRadius::same(8), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(
                if selected || hovered { 2.0 } else { 1.0 },
                Color32::from_rgba_unmultiplied(
                    accent.r(),
                    accent.g(),
                    accent.b(),
                    if selected || hovered { 230 } else { 105 },
                ),
            ),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(rect.width(), 3.0)),
            CornerRadius::same(2),
            accent,
        );
        painter.text(
            pos2(rect.left() + 22.0, rect.top() + 39.0),
            Align2::LEFT_CENTER,
            title,
            FontId::monospace(22.0),
            accent,
        );
        painter.text(
            pos2(rect.left() + 22.0, rect.top() + 79.0),
            Align2::LEFT_CENTER,
            subtitle,
            FontId::monospace(10.0),
            Color32::from_rgb(166, 191, 202),
        );
        painter.line_segment(
            [
                pos2(rect.left() + 22.0, rect.top() + 105.0),
                pos2(rect.right() - 22.0, rect.top() + 105.0),
            ],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(99, 142, 153, 100)),
        );
        painter.text(
            pos2(rect.left() + 22.0, rect.bottom() - 26.0),
            Align2::LEFT_CENTER,
            footer,
            FontId::monospace(9.0),
            Color32::from_rgb(116, 153, 166),
        );
        let indicator = if selected {
            "LINK SELECTED"
        } else {
            "SELECT LINK"
        };
        painter.text(
            pos2(rect.right() - 18.0, rect.top() + 39.0),
            Align2::RIGHT_CENTER,
            indicator,
            FontId::monospace(8.0),
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 210),
        );
    }
}

fn mix_color(left: Color32, right: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (left.r() as f32 + (right.r() as f32 - left.r() as f32) * t) as u8,
        (left.g() as f32 + (right.g() as f32 - left.g() as f32) * t) as u8,
        (left.b() as f32 + (right.b() as f32 - left.b() as f32) * t) as u8,
    )
}

fn graph_noise(graph: usize, step: usize, tick: u64) -> f32 {
    let mut value = tick
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add((graph as u64).wrapping_mul(0x85EB_CA6B))
        .wrapping_add((step as u64).wrapping_mul(0xC2B2_AE35));
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    (value % 2001) as f32 / 1000.0 - 1.0
}
