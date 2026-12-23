use egui::{pos2, Color32, Pos2, Sense, Shape, Stroke, Ui, Vec2};

fn paint_alert_triangle(ui: &mut Ui, time: f64, tooltip: &str) {
    // Request continuous repaints while an alert icon is visible on screen
    ui.request_repaint();

    let size = Vec2::splat(14.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());

    // 1. High-frequency buzz / vibration (±1.5 px horizontal jitter)
    let buzz_x = ((time * 48.0).sin() * 1.5) as f32;
    let buzz_y = ((time * 37.0).cos() * 0.5) as f32;
    let center = rect.center() + Vec2::new(buzz_x, buzz_y);

    // 2. Smooth color & glow pulse between deep crimson and bright neon red-orange
    let pulse = ((time * 7.0).sin() * 0.5 + 0.5) as f32;
    let fill_color = Color32::from_rgb(
        255,
        (35.0 + pulse * 75.0) as u8,
        (35.0 + pulse * 20.0) as u8,
    );
    let glow_alpha = (40.0 + pulse * 90.0) as u8;

    let painter = ui.painter();

    // Subtle pulsing warning aura behind the triangle
    painter.circle_filled(
        center,
        8.5,
        Color32::from_rgba_unmultiplied(255, 40, 40, glow_alpha),
    );

    // Triangle vertices (pointing up)
    let r = 6.0;
    let top = pos2(center.x, center.y - r);
    let bottom_left = pos2(center.x - r * 0.9, center.y + r * 0.75);
    let bottom_right = pos2(center.x + r * 0.9, center.y + r * 0.75);

    painter.add(Shape::convex_polygon(
        vec![top, bottom_right, bottom_left],
        fill_color,
        Stroke::new(1.0, Color32::from_rgb(255, 210, 210)),
    ));

    // Crisp exclamation mark ("!") inside the triangle
    painter.line_segment(
        [
            pos2(center.x, center.y - 2.3),
            pos2(center.x, center.y + 1.0),
        ],
        Stroke::new(1.4, Color32::from_rgb(20, 10, 10)),
    );
    painter.circle_filled(
        pos2(center.x, center.y + 2.8),
        0.8,
        Color32::from_rgb(20, 10, 10),
    );

    response.on_hover_text(tooltip);
}
