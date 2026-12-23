pub mod terminal;

use aiinc::game_window::GameWindow;

fn main() {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Singularity Horizon",
        options,
        Box::new(|_cc| Ok(Box::new(GameWindow::new(_cc)))),
    )
    .expect("run failed");
}
