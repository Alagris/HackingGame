use crate::ip::{TargetNode, TARGET_NODES};
use crate::world_seed::Link;
use egui::{
    emath::RectTransform, pos2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape,
    Stroke, Ui, Vec2,
}; // Adjust module path as needed
use std::collections::HashMap;
use std::net::Ipv4Addr;

#[derive(Clone, Copy)]
struct ArcAnimation {
    phase: f64,
    period: f64,
    duration: f64,
    lift: f32,
}

pub struct CyberWorldMap {
    /// Currently selected node hostname
    pub selected_hostname: Option<&'static str>,
    hovered_hostname: Option<&'static str>,
    hover_started_at: f64,
    arc_animations: HashMap<(Ipv4Addr, Ipv4Addr, usize), ArcAnimation>,
}

impl Default for CyberWorldMap {
    fn default() -> Self {
        Self {
            selected_hostname: None,
            hovered_hostname: None,
            hover_started_at: 0.0,
            arc_animations: HashMap::new(),
        }
    }
}

impl CyberWorldMap {
    /// Renders the map and returns the node clicked this frame, if any.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        online_nodes: &HashMap<Ipv4Addr, bool>,
        links: &[Link],
    ) -> Option<&'static TargetNode> {
        let time = ui.input(|i| i.time);
        // Keep radar rings and data arcs smoothly animating
        ui.request_repaint();

        // Allocate the available area and listen for clicks/hovers
        let desired_size = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // Background fill
        painter.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(8, 12, 18));

        // Maintain a 2:1 equirectangular aspect ratio centered inside `rect`
        let map_rect = Self::fit_aspect_rect(rect, 2.0);
        let to_screen = RectTransform::from_to(
            Rect::from_min_max(pos2(-180.0, 90.0), pos2(180.0, -90.0)),
            map_rect,
        );

        let project = |lat: f32, lon: f32| -> Pos2 { to_screen * pos2(lon, lat) };

        // 1. Draw subtle Latitude / Longitude graticule grid
        self.paint_grid(&painter, &project);

        // 2. Draw stylized procedural continent silhouettes
        self.paint_continents(&painter, &project);

        // 3. Draw animated uplink arcs from the outbreak origin to high-priority targets
        self.paint_uplink_arcs(&painter, &project, links, time);

        // 4. Draw interactive nodes and identify the hovered node.
        let mut clicked_node = None;
        let pointer_pos = response.hover_pos();
        let hovered_node = pointer_pos.and_then(|pointer| {
            TARGET_NODES.iter().find(|node| {
                let position = project(node.coords.0, node.coords.1);
                pointer.distance(position) <= 10.0
            })
        });
        let hovered_hostname = hovered_node.map(|node| node.hostname);
        if hovered_hostname != self.hovered_hostname {
            self.hovered_hostname = hovered_hostname;
            self.hover_started_at = time;
        }

        for node in TARGET_NODES {
            let screen_pos = project(node.coords.0, node.coords.1);
            let is_selected = self.selected_hostname == Some(node.hostname);
            let is_hovered = hovered_hostname == Some(node.hostname);
            let is_online = online_nodes.get(&node.ip).copied().unwrap_or(false);

            if is_hovered && response.clicked() {
                self.selected_hostname = Some(node.hostname);
                clicked_node = Some(node);
            }

            let color = if is_online {
                Color32::from_rgb(70, 255, 135)
            } else {
                Color32::from_rgb(85, 94, 103)
            };

            if is_online {
                painter.circle_filled(
                    screen_pos,
                    9.0,
                    Color32::from_rgba_unmultiplied(55, 255, 125, 32),
                );
            }

            if is_online || is_selected || is_hovered {
                let pulse = (time * 3.0).sin() as f32 * 0.5 + 0.5;
                let radius = 6.0 + pulse * if is_selected || is_hovered { 8.0 } else { 5.0 };
                let alpha = ((1.0 - pulse) * if is_online { 180.0 } else { 100.0 }) as u8;
                let ring_color = if is_online {
                    Color32::from_rgba_unmultiplied(70, 255, 135, alpha)
                } else if is_selected || is_hovered {
                    Color32::from_rgba_unmultiplied(90, 210, 255, alpha)
                } else {
                    Color32::from_rgba_unmultiplied(125, 135, 145, alpha)
                };
                painter.circle_stroke(screen_pos, radius, Stroke::new(1.5, ring_color));
            }

            painter.circle_filled(
                screen_pos,
                if is_hovered || is_selected { 5.0 } else { 3.5 },
                color,
            );
            painter.circle_filled(
                screen_pos,
                1.4,
                if is_online {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(150, 155, 160)
                },
            );
        }

        if let Some(node) = hovered_node {
            let position = project(node.coords.0, node.coords.1);
            let progress = ((time - self.hover_started_at) / 0.24).clamp(0.0, 1.0) as f32;
            self.paint_node_bubble(&painter, rect, node, position, progress);
        }

        // 5. Subtle scanline / border overlay
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgb(30, 60, 80)),
            egui::StrokeKind::Inside,
        );

        clicked_node
    }

    fn paint_node_bubble(
        &self,
        painter: &Painter,
        bounds: Rect,
        node: &TargetNode,
        point: Pos2,
        progress: f32,
    ) {
        let width = 280.0;
        let organization_lines = wrap_text(node.organization, 39);
        let description_lines = wrap_text(node.description, 39);
        let height = 68.0 + (organization_lines.len() + description_lines.len()) as f32 * 15.0;
        let left = if point.x + width + 14.0 <= bounds.right() {
            point.x + 14.0
        } else {
            point.x - width - 14.0
        }
        .clamp(
            bounds.left() + 4.0,
            (bounds.right() - width - 4.0).max(bounds.left() + 4.0),
        );
        let top = (point.y - height * 0.35).clamp(
            bounds.top() + 4.0,
            (bounds.bottom() - height - 4.0).max(bounds.top() + 4.0),
        );
        let eased = 1.0 - (1.0 - progress).powi(3);
        let bubble = Rect::from_min_size(pos2(left, top), Vec2::new(width * eased, height * eased));
        let alpha = (235.0 * eased) as u8;
        painter.rect_filled(
            bubble,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(7, 18, 27, alpha),
        );
        painter.rect_stroke(
            bubble,
            CornerRadius::same(6),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(70, 220, 170, alpha)),
            egui::StrokeKind::Inside,
        );

        if progress < 0.8 {
            return;
        }

        let text_alpha = ((progress - 0.8) * 5.0 * 255.0).clamp(0.0, 255.0) as u8;
        let text_x = left + 10.0;
        let mut y = top + 8.0;
        painter.text(
            pos2(text_x, y),
            egui::Align2::LEFT_TOP,
            node.city,
            FontId::proportional(14.0),
            Color32::from_rgba_unmultiplied(140, 255, 210, text_alpha),
        );
        y += 18.0;

        for line in organization_lines {
            painter.text(
                pos2(text_x, y),
                egui::Align2::LEFT_TOP,
                line,
                FontId::proportional(12.0),
                Color32::from_rgba_unmultiplied(220, 235, 245, text_alpha),
            );
            y += 15.0;
        }
        y += 3.0;

        for line in description_lines {
            painter.text(
                pos2(text_x, y),
                egui::Align2::LEFT_TOP,
                line,
                FontId::proportional(11.0),
                Color32::from_rgba_unmultiplied(165, 190, 205, text_alpha),
            );
            y += 14.0;
        }
        painter.text(
            pos2(text_x, y + 3.0),
            egui::Align2::LEFT_TOP,
            format!("Security: {:?}", node.security),
            FontId::proportional(11.0),
            Color32::from_rgba_unmultiplied(255, 190, 95, text_alpha),
        );
    }

    fn paint_grid(&self, painter: &Painter, project: &impl Fn(f32, f32) -> Pos2) {
        let grid_stroke = Stroke::new(0.5, Color32::from_rgba_unmultiplied(40, 90, 110, 45));
        let equator_stroke = Stroke::new(0.8, Color32::from_rgba_unmultiplied(50, 140, 160, 80));

        // Longitude lines every 30 degrees
        for lon in (-180..=180).step_by(30) {
            let x = lon as f32;
            let stroke = if lon == 0 {
                equator_stroke
            } else {
                grid_stroke
            };
            painter.line_segment([project(90.0, x), project(-90.0, x)], stroke);
        }

        // Latitude lines every 30 degrees
        for lat in (-90..=90).step_by(30) {
            let y = lat as f32;
            let stroke = if lat == 0 {
                equator_stroke
            } else {
                grid_stroke
            };
            painter.line_segment([project(y, -180.0), project(y, 180.0)], stroke);
        }
    }

    fn paint_continents(&self, painter: &Painter, project: &impl Fn(f32, f32) -> Pos2) {
        // Low-poly coastline paths, expressed as latitude/longitude points.
        let landmasses: &[&[(f32, f32)]] = &[
            // North America
            &[
                (71.0, -167.0),
                (70.0, -155.0),
                (67.0, -141.0),
                (60.0, -140.0),
                (58.0, -135.0),
                (54.0, -130.0),
                (50.0, -126.0),
                (48.0, -124.0),
                (42.0, -124.0),
                (38.0, -123.0),
                (34.0, -120.0),
                (32.0, -117.0),
                (30.0, -115.0),
                (27.0, -112.0),
                (24.0, -110.0),
                (21.0, -106.0),
                (18.0, -103.0),
                (16.0, -98.0),
                (14.0, -92.0),
                (10.0, -84.0),
                (8.0, -78.0),
                (12.0, -80.0),
                (16.0, -86.0),
                (20.0, -87.0),
                (22.0, -90.0),
                (20.0, -96.0),
                (23.0, -98.0),
                (27.0, -97.0),
                (30.0, -94.0),
                (29.0, -89.0),
                (30.0, -85.0),
                (25.0, -80.0),
                (29.0, -81.0),
                (33.0, -78.0),
                (36.0, -75.0),
                (40.0, -73.0),
                (43.0, -70.0),
                (46.0, -64.0),
                (50.0, -56.0),
                (54.0, -58.0),
                (59.0, -64.0),
                (63.0, -70.0),
                (67.0, -82.0),
                (71.0, -95.0),
                (73.0, -108.0),
                (72.0, -125.0),
                (72.0, -145.0),
            ],
            // South America
            &[
                (12.0, -72.0),
                (10.0, -62.0),
                (7.0, -53.0),
                (2.0, -49.0),
                (-5.0, -35.0),
                (-15.0, -39.0),
                (-23.0, -43.0),
                (-30.0, -50.0),
                (-38.0, -53.0),
                (-46.0, -57.0),
                (-53.0, -68.0),
                (-55.0, -72.0),
                (-48.0, -75.0),
                (-40.0, -73.0),
                (-30.0, -71.0),
                (-20.0, -70.0),
                (-10.0, -77.0),
                (-4.0, -81.0),
                (2.0, -78.0),
                (7.0, -77.0),
            ],
            // Europe
            &[
                (36.0, -10.0),
                (43.0, -9.0),
                (47.0, -6.0),
                (51.0, 2.0),
                (54.0, 8.0),
                (58.0, 7.0),
                (61.0, 5.0),
                (64.0, 10.0),
                (67.0, 14.0),
                (71.0, 21.0),
                (70.0, 29.0),
                (66.0, 30.0),
                (63.0, 28.0),
                (60.0, 31.0),
                (56.0, 37.0),
                (53.0, 40.0),
                (48.0, 38.0),
                (45.0, 35.0),
                (42.0, 29.0),
                (40.0, 26.0),
                (41.0, 20.0),
                (38.0, 16.0),
                (40.0, 12.0),
                (43.0, 8.0),
                (43.0, 3.0),
                (39.0, 0.0),
                (36.0, -5.0),
            ],
            // Great Britain and Ireland
            &[
                (59.0, -3.0),
                (58.0, -6.0),
                (55.0, -6.0),
                (51.0, -5.0),
                (50.0, -2.0),
                (52.0, 1.0),
                (55.0, 0.0),
                (57.0, -2.0),
            ],
            // Africa
            &[
                (36.0, -6.0),
                (37.0, 10.0),
                (32.0, 25.0),
                (31.0, 32.0),
                (22.0, 37.0),
                (12.0, 44.0),
                (11.0, 51.0),
                (2.0, 42.0),
                (-10.0, 40.0),
                (-18.0, 36.0),
                (-26.0, 33.0),
                (-34.0, 25.0),
                (-35.0, 18.0),
                (-28.0, 17.0),
                (-18.0, 12.0),
                (-5.0, 12.0),
                (4.0, 9.0),
                (5.0, -2.0),
                (15.0, -17.0),
                (22.0, -17.0),
                (27.0, -13.0),
                (31.0, -10.0),
            ],
            // Asia
            &[
                (41.0, 29.0),
                (45.0, 38.0),
                (53.0, 40.0),
                (60.0, 50.0),
                (66.0, 60.0),
                (71.0, 75.0),
                (73.0, 95.0),
                (72.0, 120.0),
                (69.0, 145.0),
                (64.0, 170.0),
                (58.0, 163.0),
                (53.0, 145.0),
                (48.0, 140.0),
                (44.0, 134.0),
                (41.0, 130.0),
                (38.0, 128.0),
                (35.0, 127.0),
                (31.0, 122.0),
                (25.0, 120.0),
                (22.0, 114.0),
                (18.0, 110.0),
                (10.0, 108.0),
                (1.0, 104.0),
                (6.0, 97.0),
                (20.0, 97.0),
                (23.0, 90.0),
                (21.0, 82.0),
                (8.0, 78.0),
                (7.0, 74.0),
                (13.0, 71.0),
                (21.0, 70.0),
                (25.0, 65.0),
                (28.0, 57.0),
                (30.0, 50.0),
                (26.0, 44.0),
                (31.0, 34.0),
            ],
            // Japan
            &[
                (45.0, 142.0),
                (43.0, 146.0),
                (39.0, 143.0),
                (36.0, 140.0),
                (34.0, 136.0),
                (33.0, 132.0),
                (36.0, 134.0),
                (39.0, 139.0),
                (42.0, 140.0),
            ],
            // Greenland
            &[
                (83.0, -42.0),
                (81.0, -18.0),
                (75.0, -20.0),
                (70.0, -27.0),
                (60.0, -44.0),
                (63.0, -52.0),
                (70.0, -55.0),
                (77.0, -62.0),
                (81.0, -52.0),
            ],
            // Australia
            &[
                (-11.0, 131.0),
                (-12.0, 136.0),
                (-14.0, 129.0),
                (-18.0, 122.0),
                (-22.0, 114.0),
                (-29.0, 113.0),
                (-35.0, 117.0),
                (-38.0, 129.0),
                (-36.0, 137.0),
                (-39.0, 146.0),
                (-35.0, 150.0),
                (-28.0, 153.0),
                (-20.0, 149.0),
                (-16.0, 145.0),
                (-11.0, 142.0),
            ],
            // Antarctica
            &[
                (-70.0, -180.0),
                (-74.0, -120.0),
                (-71.0, -60.0),
                (-77.0, 0.0),
                (-70.0, 60.0),
                (-73.0, 120.0),
                (-69.0, 180.0),
                (-85.0, 180.0),
                (-85.0, -180.0),
            ],
            // Madagascar
            &[
                (-12.0, 49.0),
                (-17.0, 50.0),
                (-25.0, 47.0),
                (-24.0, 44.0),
                (-17.0, 43.0),
                (-12.0, 46.0),
            ],
        ];

        let fill = Color32::from_rgba_unmultiplied(18, 45, 58, 140);
        let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(45, 135, 155, 160));

        for poly in landmasses {
            let points: Vec<Pos2> = poly.iter().map(|&(lat, lon)| project(lat, lon)).collect();
            for triangle in triangulate_polygon(&points) {
                painter.add(Shape::convex_polygon(triangle.to_vec(), fill, Stroke::NONE));
            }
            painter.add(Shape::closed_line(points, stroke));
        }
    }

    fn paint_uplink_arcs(
        &mut self,
        painter: &Painter,
        project: &impl Fn(f32, f32) -> Pos2,
        links: &[Link],
        time: f64,
    ) {
        for (index, link) in links.iter().enumerate() {
            let key = (link.from.ip, link.to.ip, index);
            let animation = *self
                .arc_animations
                .entry(key)
                .or_insert_with(|| ArcAnimation {
                    phase: rand::random_range(0.0..8.0),
                    period: rand::random_range(4.0..11.0),
                    duration: rand::random_range(0.9..2.0),
                    lift: rand::random_range(0.12..0.34)
                        * if rand::random::<bool>() { 1.0 } else { -1.0 },
                });
            let cycle = (time + animation.phase).rem_euclid(animation.period);
            if cycle >= animation.duration {
                continue;
            }

            let progress = (cycle / animation.duration) as f32;
            let fade_in = (progress / 0.16).min(1.0);
            let fade_out = ((1.0 - progress) / 0.2).min(1.0);
            let alpha = (150.0 * fade_in * fade_out) as u8;
            let start = project(link.from.coords.0, link.from.coords.1);
            let end = project(link.to.coords.0, link.to.coords.1);
            let mid = start.lerp(end, 0.5) - Vec2::new(0.0, start.distance(end) * animation.lift);
            let color = match link.difficulty {
                crate::exploits::exploit_db::DifficultyLevel::Easy => {
                    Color32::from_rgb(70, 225, 190)
                }
                crate::exploits::exploit_db::DifficultyLevel::Medium => {
                    Color32::from_rgb(255, 190, 75)
                }
                crate::exploits::exploit_db::DifficultyLevel::Hard => {
                    Color32::from_rgb(230, 90, 220)
                }
            };

            let point_at = |t: f32| {
                let inv = 1.0 - t;
                pos2(
                    inv * inv * start.x + 2.0 * inv * t * mid.x + t * t * end.x,
                    inv * inv * start.y + 2.0 * inv * t * mid.y + t * t * end.y,
                )
            };
            let points = (0..=24)
                .map(|step| point_at(step as f32 / 24.0))
                .collect::<Vec<_>>();
            painter.add(Shape::line(
                points,
                Stroke::new(1.1, color.gamma_multiply(alpha as f32 / 255.0)),
            ));

            let packet = point_at(progress);
            painter.circle_filled(
                packet,
                6.0,
                color.gamma_multiply((alpha as f32 / 255.0) * 0.25),
            );
            painter.circle_filled(
                packet,
                2.4,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
            );
        }
    }

    fn fit_aspect_rect(bounds: Rect, target_aspect: f32) -> Rect {
        let current_aspect = bounds.width() / bounds.height().max(1.0);
        let size = if current_aspect > target_aspect {
            Vec2::new(bounds.height() * target_aspect, bounds.height())
        } else {
            Vec2::new(bounds.width(), bounds.width() / target_aspect)
        };
        Rect::from_center_size(bounds.center(), size)
    }
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + word.chars().count() + 1 > max_chars {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn triangulate_polygon(points: &[Pos2]) -> Vec<[Pos2; 3]> {
    if points.len() < 3 {
        return Vec::new();
    }

    let signed_area = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f32>();
    let winding = if signed_area >= 0.0 { 1.0 } else { -1.0 };
    let mut remaining = (0..points.len()).collect::<Vec<_>>();
    let mut triangles = Vec::with_capacity(points.len() - 2);

    while remaining.len() > 3 {
        let mut ear = None;
        for i in 0..remaining.len() {
            let prev = remaining[(i + remaining.len() - 1) % remaining.len()];
            let curr = remaining[i];
            let next = remaining[(i + 1) % remaining.len()];
            let a = points[prev];
            let b = points[curr];
            let c = points[next];
            if cross(a, b, c) * winding <= 0.001 {
                continue;
            }

            let contains_vertex = remaining.iter().copied().any(|candidate| {
                candidate != prev
                    && candidate != curr
                    && candidate != next
                    && point_in_triangle(points[candidate], a, b, c, winding)
            });
            if !contains_vertex {
                ear = Some((i, [a, b, c]));
                break;
            }
        }

        let Some((index, triangle)) = ear else {
            return triangles;
        };
        triangles.push(triangle);
        remaining.remove(index);
    }

    if remaining.len() == 3 {
        triangles.push([
            points[remaining[0]],
            points[remaining[1]],
            points[remaining[2]],
        ]);
    }
    triangles
}

fn cross(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn point_in_triangle(point: Pos2, a: Pos2, b: Pos2, c: Pos2, winding: f32) -> bool {
    cross(a, b, point) * winding >= -0.001
        && cross(b, c, point) * winding >= -0.001
        && cross(c, a, point) * winding >= -0.001
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangulation_preserves_concave_low_poly_continent_shapes() {
        let polygon = [
            pos2(0.0, 0.0),
            pos2(4.0, 0.0),
            pos2(4.0, 4.0),
            pos2(2.0, 2.0),
            pos2(0.0, 4.0),
        ];
        let triangles = triangulate_polygon(&polygon);
        let filled_area = triangles
            .iter()
            .map(|[a, b, c]| cross(*a, *b, *c).abs() * 0.5)
            .sum::<f32>();

        assert_eq!(triangles.len(), polygon.len() - 2);
        assert_eq!(filled_area, 12.0);
    }
}
