fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Hexenwerk",
        options,
        Box::new(|_cc| Ok(Box::new(HexenwerkApp::default()))),
    )
}

#[derive(Default)]
struct HexenwerkApp;

impl eframe::App for HexenwerkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Hexenwerk");
            ui.label("Hallo aus Hexenwerk!");
        });
    }
}
