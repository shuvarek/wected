mod app;
mod color;
mod document;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1100.0, 750.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Wected — edytor SVG",
        options,
        Box::new(|creation_context| Box::new(app::WectedApp::new(creation_context))),
    )
}
