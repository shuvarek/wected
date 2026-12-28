use eframe::egui;

#[derive(Clone, Debug)]
pub struct ColorEditor {
    value: String,
    rgb: [u8; 3],
    none: bool,
    valid: bool,
}

impl ColorEditor {
    pub fn new(value: &str) -> Self {
        let mut editor = Self {
            value: value.to_string(),
            rgb: [0, 0, 0],
            none: false,
            valid: false,
        };
        editor.parse();
        editor
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn rgb(&self) -> [u8; 3] {
        self.rgb
    }

    pub fn none(&self) -> bool {
        self.none
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn set_rgb(&mut self, rgb: [u8; 3]) {
        self.rgb = rgb;
        self.none = false;
        self.value = rgb_to_hex(rgb);
        self.valid = true;
    }

    pub fn set_none(&mut self, none: bool) {
        self.none = none;
        self.value = if none {
            "none".to_string()
        } else {
            rgb_to_hex(self.rgb)
        };
        self.valid = true;
    }

    fn parse(&mut self) {
        match parse_svg_color(&self.value) {
            Some((rgb, none)) => {
                self.rgb = rgb;
                self.none = none;
                self.valid = true;
            }
            None => self.valid = false,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, label: &str) -> Result<bool, String> {
        let mut commit = false;
        ui.label(label);
        ui.horizontal(|ui| {
            let mut rgb = self.rgb;
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                self.set_rgb(rgb);
                commit = true;
            }

            let text = ui.add(egui::TextEdit::singleline(&mut self.value).desired_width(90.0));
            if text.changed() {
                self.parse();
                if self.valid {
                    commit = true;
                }
            }
            let enter = ui.input(|input| input.key_pressed(egui::Key::Enter)) && text.has_focus();
            if (text.lost_focus() || enter) && self.valid {
                commit = true;
            }

            let mut none = self.none;
            if ui.checkbox(&mut none, "brak").changed() {
                self.set_none(none);
                commit = true;
            }
        });

        if self.valid {
            Ok(commit)
        } else {
            Err(format!("Nieobsługiwany kolor SVG: {}", self.value))
        }
    }
}

fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn parse_svg_color(value: &str) -> Option<([u8; 3], bool)> {
    let value = value.trim().to_ascii_lowercase();
    if value == "none" || value == "transparent" {
        return Some(([0, 0, 0], true));
    }
    if let Some(hex) = value.strip_prefix('#') {
        return parse_hex_color(hex).map(|rgb| (rgb, false));
    }
    if let Some(inner) = value
        .strip_prefix("rgb(")
        .and_then(|value| value.strip_suffix(')'))
    {
        let components: Vec<&str> = inner.split(',').collect();
        if components.len() != 3 {
            return None;
        }
        let mut rgb = [0; 3];
        for (index, component) in components.iter().enumerate() {
            rgb[index] = component.trim().parse().ok()?;
        }
        return Some((rgb, false));
    }
    let rgb = match value.as_str() {
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "red" => [255, 0, 0],
        "green" => [0, 128, 0],
        "lime" => [0, 255, 0],
        "blue" => [0, 0, 255],
        "yellow" => [255, 255, 0],
        "cyan" | "aqua" => [0, 255, 255],
        "magenta" | "fuchsia" => [255, 0, 255],
        "gray" | "grey" => [128, 128, 128],
        "silver" => [192, 192, 192],
        "orange" => [255, 165, 0],
        "purple" => [128, 0, 128],
        "pink" => [255, 192, 203],
        "brown" => [165, 42, 42],
        "navy" => [0, 0, 128],
        "teal" => [0, 128, 128],
        "olive" => [128, 128, 0],
        "maroon" => [128, 0, 0],
        _ => return None,
    };
    Some((rgb, false))
}

fn parse_hex_color(hex: &str) -> Option<[u8; 3]> {
    match hex.len() {
        3 => {
            let mut rgb = [0; 3];
            for (index, component) in hex.chars().enumerate() {
                let value = component.to_digit(16)? as u8;
                rgb[index] = value * 17;
            }
            Some(rgb)
        }
        6 => {
            let mut rgb = [0; 3];
            for index in 0..3 {
                rgb[index] = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok()?;
            }
            Some(rgb)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_named_colors() {
        let editor = ColorEditor::new("#f00");
        assert_eq!(editor.rgb(), [255, 0, 0]);
        assert!(!editor.none());
        assert!(editor.is_valid());

        let editor = ColorEditor::new("rgb(1, 2, 3)");
        assert_eq!(editor.rgb(), [1, 2, 3]);

        let editor = ColorEditor::new("red");
        assert_eq!(editor.rgb(), [255, 0, 0]);
    }

    #[test]
    fn supports_none_and_rejects_unsupported_values() {
        let editor = ColorEditor::new("none");
        assert!(editor.none());
        assert!(editor.is_valid());

        let editor = ColorEditor::new("url(#gradient)");
        assert!(!editor.is_valid());
    }

    #[test]
    fn picker_value_is_written_as_svg_hex() {
        let mut editor = ColorEditor::new("#000000");
        editor.set_rgb([18, 52, 86]);
        assert_eq!(editor.value(), "#123456");
        assert!(!editor.none());

        editor.set_none(true);
        assert_eq!(editor.value(), "none");
        assert!(editor.none());
    }
}
