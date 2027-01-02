use crate::color::ColorEditor;
use crate::document::{LayerDirection, Point, Rect, ShapeKind, Style, SvgDocument};
use eframe::egui::{self, Color32, Pos2, Rect as EguiRect, Sense, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Select,
    Rect,
    Ellipse,
    Line,
    Path,
}

impl Tool {
    fn label(self) -> &'static str {
        match self {
            Self::Select => "Wybieranie",
            Self::Rect => "Prostokąt",
            Self::Ellipse => "Elipsa",
            Self::Line => "Linia",
            Self::Path => "Ścieżka odręczna",
        }
    }
}

struct DragState {
    id: String,
    start: Point,
    current: Point,
}

struct Draft {
    tool: Tool,
    start: Point,
    current: Point,
    points: Vec<Point>,
}

pub struct WectedApp {
    document: SvgDocument,
    file_path: String,
    status: String,
    tool: Tool,
    selected_id: Option<String>,
    fill_color: ColorEditor,
    stroke_color: ColorEditor,
    style_width: String,
    geometry: Rect,
    zoom: f32,
    pan: Vec2,
    texture: Option<egui::TextureHandle>,
    texture_dirty: bool,
    drag: Option<DragState>,
    draft: Option<Draft>,
    last_pointer: Option<Pos2>,
}

impl WectedApp {
    pub fn new(_creation_context: &eframe::CreationContext<'_>) -> Self {
        Self {
            document: SvgDocument::new(800.0, 600.0).expect("default SVG must be valid"),
            file_path: "nowy.svg".to_string(),
            status: "Otwórz istniejący plik SVG lub utwórz nowy dokument.".to_string(),
            tool: Tool::Select,
            selected_id: None,
            fill_color: ColorEditor::new("#000000"),
            stroke_color: ColorEditor::new("#000000"),
            style_width: "1".to_string(),
            geometry: Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
            },
            zoom: 1.0,
            pan: Vec2::ZERO,
            texture: None,
            texture_dirty: true,
            drag: None,
            draft: None,
            last_pointer: None,
        }
    }

    fn open_file(&mut self) {
        match SvgDocument::open(self.file_path.trim()) {
            Ok(document) => {
                self.document = document;
                self.selected_id = None;
                self.drag = None;
                self.draft = None;
                self.texture_dirty = true;
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
                self.status = format!("Otwarto {}", self.file_path);
            }
            Err(error) => self.status = error,
        }
    }

    fn save_file(&mut self) {
        if self.file_path.trim().is_empty() {
            self.status = "Podaj ścieżkę pliku SVG.".to_string();
            return;
        }
        match self.document.save(self.file_path.trim()) {
            Ok(()) => self.status = format!("Zapisano {}", self.file_path),
            Err(error) => self.status = error,
        }
    }

    fn new_file(&mut self) {
        match SvgDocument::new(800.0, 600.0) {
            Ok(document) => {
                self.document = document;
                self.file_path = "nowy.svg".to_string();
                self.selected_id = None;
                self.drag = None;
                self.draft = None;
                self.texture_dirty = true;
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
                self.status = "Utworzono nowy dokument.".to_string();
            }
            Err(error) => self.status = error,
        }
    }

    fn select_shape(&mut self, id: Option<String>) {
        self.selected_id = id.clone();
        if let Some(id) = id {
            if let Some(style) = self.document.style(&id) {
                self.fill_color = ColorEditor::new(&style.fill);
                self.stroke_color = ColorEditor::new(&style.stroke);
                self.style_width = style.stroke_width;
            }
        }
        self.sync_geometry_from_selected();
    }

    fn sync_geometry_from_selected(&mut self) {
        if let Some(bounds) = self.selected_id.as_ref().and_then(|id| {
            self.document
                .shapes()
                .iter()
                .find(|shape| &shape.id == id)
                .and_then(|shape| shape.bounds)
        }) {
            self.geometry = bounds;
        }
    }

    fn current_style(&self) -> Style {
        Style {
            fill: self.fill_color.value().to_string(),
            stroke: self.stroke_color.value().to_string(),
            stroke_width: self.style_width.clone(),
        }
    }

    fn apply_style(&mut self) {
        if !self.fill_color.is_valid() || !self.stroke_color.is_valid() {
            self.status = "Najpierw popraw nieprawidłową wartość koloru.".to_string();
            return;
        }
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        let style = self.current_style();
        let result = self.document.set_style(&id, &style);
        self.finish_edit(result, "Zapisano styl obiektu.");
    }

    fn apply_geometry(&mut self) {
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        match self.document.set_bounds(&id, self.geometry) {
            Ok(()) => {
                self.texture_dirty = true;
                self.status = "Zapisano geometrię obiektu.".to_string();
                self.sync_geometry_from_selected();
            }
            Err(error) => self.status = error,
        }
    }

    fn delete_selected(&mut self) {
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        let result = self.document.delete_shape(&id);
        self.selected_id = None;
        self.finish_edit(result, "Usunięto obiekt.");
    }

    fn move_selected_layer(&mut self, direction: LayerDirection) {
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        match self.document.move_layer(&id, direction) {
            Ok(true) => {
                self.texture_dirty = true;
                self.status = "Zmieniono kolejność elementów SVG.".to_string();
            }
            Ok(false) => {
                self.status = "Element jest już na tej krawędzi kolejności.".to_string();
            }
            Err(error) => self.status = error,
        }
    }

    fn finish_edit(&mut self, result: Result<(), String>, success: &str) {
        match result {
            Ok(()) => {
                self.texture_dirty = true;
                self.status = success.to_string();
            }
            Err(error) => self.status = error,
        }
    }

    fn sync_texture(&mut self, context: &egui::Context) {
        if !self.texture_dirty {
            return;
        }
        let rendered = self.document.rendered();
        let image = egui::ColorImage::from_rgba_premultiplied(
            [rendered.width as usize, rendered.height as usize],
            &rendered.rgba,
        );
        self.texture =
            Some(context.load_texture("wected-svg-preview", image, egui::TextureOptions::LINEAR));
        self.texture_dirty = false;
    }

    fn view(&self, canvas: EguiRect) -> (f32, Pos2) {
        let fit =
            (canvas.width() / self.document.width()).min(canvas.height() / self.document.height());
        let scale = (fit * self.zoom).max(0.001);
        let size = Vec2::new(
            self.document.width() * scale,
            self.document.height() * scale,
        );
        let offset = canvas.center() - size * 0.5 + self.pan;
        (scale, offset)
    }

    fn hit_test(&self, point: Point, tolerance: f32) -> Option<String> {
        self.document
            .shapes()
            .iter()
            .rev()
            .find(|shape| {
                let Some(bounds) = shape.bounds else {
                    return false;
                };
                point.x >= bounds.x - tolerance
                    && point.x <= bounds.x + bounds.width + tolerance
                    && point.y >= bounds.y - tolerance
                    && point.y <= bounds.y + bounds.height + tolerance
            })
            .map(|shape| shape.id.clone())
    }

    fn create_from_draft(&mut self, draft: &Draft) -> Result<(), String> {
        if !self.fill_color.is_valid() || !self.stroke_color.is_valid() {
            return Err("Najpierw popraw nieprawidłową wartość koloru.".to_string());
        }
        let style = self.current_style();
        let mut stroke_style = style.clone();
        stroke_style.fill = "none".to_string();
        let previous_shape_count = self.document.shapes().len();
        let result = match draft.tool {
            Tool::Rect => self
                .document
                .add_rect_with_style(Rect::from_points(draft.start, draft.current), &style),
            Tool::Ellipse => self
                .document
                .add_ellipse_with_style(Rect::from_points(draft.start, draft.current), &style),
            Tool::Line => {
                self.document
                    .add_line_with_style(draft.start, draft.current, &stroke_style)
            }
            Tool::Path => {
                let mut points = draft.points.clone();
                if points.last() != Some(&draft.current) {
                    points.push(draft.current);
                }
                self.document.add_path_with_style(&points, &stroke_style)
            }
            Tool::Select => Ok(()),
        };
        if result.is_ok() && self.document.shapes().len() > previous_shape_count {
            let id = self.document.shapes().last().map(|shape| shape.id.clone());
            self.select_shape(id);
        }
        result
    }

    fn show_canvas(&mut self, ui: &mut egui::Ui) {
        let (canvas, response) =
            ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let pointer = ui.ctx().input(|input| input.pointer.interact_pos());
        let scroll = ui.ctx().input(|input| input.raw_scroll_delta.y);
        if response.hovered() && scroll != 0.0 {
            self.zoom = (self.zoom * (1.0 - scroll * 0.001)).clamp(0.1, 8.0);
        }
        if ui.ctx().input(|input| input.pointer.middle_down()) {
            if let (Some(pointer), Some(last_pointer)) = (pointer, self.last_pointer) {
                self.pan += pointer - last_pointer;
            }
        }
        self.last_pointer = pointer;

        let (scale, offset) = self.view(canvas);
        let to_screen = |point: Point| -> Pos2 {
            Pos2::new(offset.x + point.x * scale, offset.y + point.y * scale)
        };
        let to_document = |point: Pos2| -> Point {
            Point::new((point.x - offset.x) / scale, (point.y - offset.y) / scale)
        };
        let primary_pressed = ui.ctx().input(|input| input.pointer.primary_pressed());
        let primary_down = ui.ctx().input(|input| input.pointer.primary_down());
        let primary_released = ui.ctx().input(|input| input.pointer.primary_released());
        let pointer_inside =
            response.hovered() && pointer.map(|point| canvas.contains(point)).unwrap_or(false);

        if primary_pressed && pointer_inside {
            if let Some(pointer) = pointer {
                let point = to_document(pointer);
                if self.tool == Tool::Select {
                    let hit = self.hit_test(point, 5.0 / scale);
                    if let Some(id) = hit.clone() {
                        self.drag = Some(DragState {
                            id,
                            start: point,
                            current: point,
                        });
                    }
                    self.select_shape(hit);
                } else {
                    self.draft = Some(Draft {
                        tool: self.tool,
                        start: point,
                        current: point,
                        points: vec![point],
                    });
                }
            }
        }

        if primary_down {
            if let Some(pointer) = pointer {
                let point = to_document(pointer);
                if let Some(drag) = &mut self.drag {
                    drag.current = point;
                }
                if let Some(draft) = &mut self.draft {
                    draft.current = point;
                    if draft.tool == Tool::Path {
                        let last = draft.points.last().copied().unwrap_or(draft.start);
                        let distance = (point.x - last.x).hypot(point.y - last.y);
                        if distance * scale > 2.0 {
                            draft.points.push(point);
                        }
                    }
                }
            }
        }

        if primary_released {
            if let Some(drag) = self.drag.take() {
                let dx = drag.current.x - drag.start.x;
                let dy = drag.current.y - drag.start.y;
                if dx.abs() > 0.001 || dy.abs() > 0.001 {
                    let result = self.document.move_shape(&drag.id, dx, dy);
                    self.finish_edit(result, "Przesunięto obiekt.");
                    self.sync_geometry_from_selected();
                }
            }
            if let Some(draft) = self.draft.take() {
                let result = self.create_from_draft(&draft);
                self.finish_edit(result, "Dodano obiekt.");
            }
        }

        let painter = ui.painter_at(canvas);
        painter.rect_filled(canvas, 0.0, Color32::from_gray(45));
        let document_size = Vec2::new(
            self.document.width() * scale,
            self.document.height() * scale,
        );
        let document_rect = EguiRect::from_min_size(offset, document_size);
        painter.rect_filled(document_rect, 0.0, Color32::WHITE);
        if let Some(texture_id) = self.texture.as_ref().map(|texture| texture.id()) {
            painter.image(
                texture_id,
                document_rect,
                EguiRect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        painter.rect_stroke(
            document_rect,
            0.0,
            Stroke::new(1.0_f32, Color32::from_gray(150)),
        );

        let selected_bounds = self.selected_id.as_ref().and_then(|id| {
            self.document
                .shapes()
                .iter()
                .find(|shape| &shape.id == id)
                .and_then(|shape| shape.bounds)
        });
        if let Some(bounds) = selected_bounds {
            let bounds = if let Some(drag) = &self.drag {
                bounds.translated(drag.current.x - drag.start.x, drag.current.y - drag.start.y)
            } else {
                bounds
            };
            let top_left = to_screen(Point::new(bounds.x, bounds.y));
            let bottom_right = to_screen(Point::new(
                bounds.x + bounds.width,
                bounds.y + bounds.height,
            ));
            painter.rect_stroke(
                EguiRect::from_min_max(top_left, bottom_right).expand(2.0),
                0.0,
                Stroke::new(1.5_f32, Color32::from_rgb(30, 120, 255)),
            );
        }

        if let Some(draft) = &self.draft {
            let fill = if self.fill_color.none() {
                Color32::TRANSPARENT
            } else {
                let rgb = self.fill_color.rgb();
                Color32::from_rgb(rgb[0], rgb[1], rgb[2])
            };
            let stroke_color = if self.stroke_color.none() {
                Color32::TRANSPARENT
            } else {
                let rgb = self.stroke_color.rgb();
                Color32::from_rgb(rgb[0], rgb[1], rgb[2])
            };
            let stroke = Stroke::new(1.5_f32, stroke_color);
            match draft.tool {
                Tool::Rect | Tool::Ellipse => {
                    let bounds = Rect::from_points(draft.start, draft.current);
                    let top_left = to_screen(Point::new(bounds.x, bounds.y));
                    let bottom_right = to_screen(Point::new(
                        bounds.x + bounds.width,
                        bounds.y + bounds.height,
                    ));
                    let preview_rect = EguiRect::from_min_max(top_left, bottom_right);
                    if draft.tool == Tool::Rect {
                        painter.rect_filled(preview_rect, 0.0, fill);
                    }
                    painter.rect_stroke(preview_rect, 0.0, stroke);
                }
                Tool::Line => {
                    painter
                        .line_segment([to_screen(draft.start), to_screen(draft.current)], stroke);
                }
                Tool::Path => {
                    let points: Vec<Pos2> = draft
                        .points
                        .iter()
                        .copied()
                        .map(to_screen)
                        .chain(std::iter::once(to_screen(draft.current)))
                        .collect();
                    for segment in points.windows(2) {
                        painter.line_segment([segment[0], segment[1]], stroke);
                    }
                }
                Tool::Select => {}
            }
        }
    }
}

impl eframe::App for WectedApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_texture(context);

        eframe::egui::TopBottomPanel::top("file_bar").show(context, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Nowy").clicked() {
                    self.new_file();
                }
                ui.label("Plik SVG:");
                ui.add(egui::TextEdit::singleline(&mut self.file_path).desired_width(320.0));
                if ui.button("Otwórz").clicked() {
                    self.open_file();
                }
                if ui.button("Zapisz").clicked() {
                    self.save_file();
                }
            });
        });

        eframe::egui::TopBottomPanel::top("geometry_bar").show(context, |ui| {
            let enabled = self.selected_id.is_some();
            let mut geometry_changed = false;
            ui.horizontal(|ui| {
                ui.label(if enabled {
                    "Geometria zaznaczonej figury:"
                } else {
                    "Geometria (zaznacz figurę):"
                });
                ui.label("X:");
                geometry_changed |= ui
                    .add_enabled(
                        enabled,
                        egui::DragValue::new(&mut self.geometry.x).speed(1.0),
                    )
                    .changed();
                ui.label("Y:");
                geometry_changed |= ui
                    .add_enabled(
                        enabled,
                        egui::DragValue::new(&mut self.geometry.y).speed(1.0),
                    )
                    .changed();
                ui.label("Szerokość:");
                geometry_changed |= ui
                    .add_enabled(
                        enabled,
                        egui::DragValue::new(&mut self.geometry.width).speed(1.0),
                    )
                    .changed();
                ui.label("Wysokość:");
                geometry_changed |= ui
                    .add_enabled(
                        enabled,
                        egui::DragValue::new(&mut self.geometry.height).speed(1.0),
                    )
                    .changed();
            });
            if geometry_changed {
                self.apply_geometry();
            }
        });

        eframe::egui::SidePanel::left("tool_panel")
            .default_width(220.0)
            .show(context, |ui| {
                ui.heading("Narzędzia");
                for tool in [
                    Tool::Select,
                    Tool::Rect,
                    Tool::Ellipse,
                    Tool::Line,
                    Tool::Path,
                ] {
                    ui.selectable_value(&mut self.tool, tool, tool.label());
                }
                ui.separator();
                match self.tool {
                    Tool::Select => {
                        ui.label("Kliknij obiekt, aby go wybrać. Przeciągnij, aby przesunąć.")
                    }
                    Tool::Rect => ui.label("Przeciągnij, aby narysować prostokąt."),
                    Tool::Ellipse => ui.label("Przeciągnij, aby narysować elipsę."),
                    Tool::Line => ui.label("Przeciągnij, aby narysować linię."),
                    Tool::Path => ui.label("Rysuj odręcznie i puść przycisk myszy."),
                };
                ui.separator();
                ui.label("Powiększenie");
                ui.add(egui::Slider::new(&mut self.zoom, 0.1..=8.0));
                if ui.button("Dopasuj widok").clicked() {
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                }
                ui.separator();
                ui.heading(if self.selected_id.is_some() {
                    "Kolory zaznaczonej figury"
                } else {
                    "Kolory rysowania"
                });
                let fill_changed = match self.fill_color.show(ui, "Wypełnienie") {
                    Ok(changed) => changed,
                    Err(error) => {
                        self.status = error;
                        false
                    }
                };
                let stroke_changed = match self.stroke_color.show(ui, "Obrys") {
                    Ok(changed) => changed,
                    Err(error) => {
                        self.status = error;
                        false
                    }
                };
                if (fill_changed || stroke_changed)
                    && self.fill_color.is_valid()
                    && self.stroke_color.is_valid()
                {
                    self.apply_style();
                }
                ui.label("Te wartości są używane przy rysowaniu nowych figur.");
                ui.separator();
                if let Some(id) = self.selected_id.clone() {
                    let kind = self
                        .document
                        .shapes()
                        .iter()
                        .find(|shape| shape.id == id)
                        .map(|shape| shape.kind)
                        .unwrap_or(ShapeKind::Path);
                    ui.label(format!("Wybrano: {}", kind.label()));
                    ui.label("Kolejność warstw:");
                    ui.horizontal(|ui| {
                        if ui.button("Wyżej").clicked() {
                            self.move_selected_layer(LayerDirection::Forward);
                        }
                        if ui.button("Niżej").clicked() {
                            self.move_selected_layer(LayerDirection::Backward);
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Najwyżej").clicked() {
                            self.move_selected_layer(LayerDirection::Front);
                        }
                        if ui.button("Najniżej").clicked() {
                            self.move_selected_layer(LayerDirection::Back);
                        }
                    });
                    ui.label("Grubość obrysu:");
                    ui.text_edit_singleline(&mut self.style_width);
                    if ui.button("Zastosuj styl").clicked() {
                        self.apply_style();
                    }
                    if ui.button("Usuń obiekt").clicked() {
                        self.delete_selected();
                    }
                } else {
                    ui.label("Nie wybrano obiektu.");
                }
                ui.separator();
                ui.label(format!("Obiekty: {}", self.document.shapes().len()));
                ui.label("Nieobsługiwane elementy SVG są zachowywane.");
            });

        eframe::egui::CentralPanel::default().show(context, |ui| {
            self.show_canvas(ui);
        });

        eframe::egui::TopBottomPanel::bottom("status_bar").show(context, |ui| {
            ui.label(&self.status);
        });
    }
}
