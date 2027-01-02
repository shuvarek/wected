use resvg::{tiny_skia, usvg};
use std::{collections::HashSet, fs, path::Path};
use xmltree::{Element, XMLNode};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Option<Self> {
        if x.is_finite()
            && y.is_finite()
            && width.is_finite()
            && height.is_finite()
            && width >= 0.0
            && height >= 0.0
        {
            Some(Self {
                x,
                y,
                width,
                height,
            })
        } else {
            None
        }
    }

    pub fn from_points(a: Point, b: Point) -> Self {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        Self {
            x,
            y,
            width: (a.x - b.x).abs(),
            height: (a.y - b.y).abs(),
        }
    }

    pub fn translated(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Rect,
    Ellipse,
    Line,
    Path,
    Polygon,
    Polyline,
}

impl ShapeKind {
    fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "rect" => Some(Self::Rect),
            "ellipse" => Some(Self::Ellipse),
            "line" => Some(Self::Line),
            "path" => Some(Self::Path),
            "polygon" => Some(Self::Polygon),
            "polyline" => Some(Self::Polyline),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rect => "prostokąt",
            Self::Ellipse => "elipsa",
            Self::Line => "linia",
            Self::Path => "ścieżka",
            Self::Polygon => "wielokąt",
            Self::Polyline => "linie łamana",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerDirection {
    Forward,
    Backward,
    Front,
    Back,
}

#[derive(Clone, Debug)]
pub struct Shape {
    pub id: String,
    pub kind: ShapeKind,
    pub bounds: Option<Rect>,
    element_path: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub fill: String,
    pub stroke: String,
    pub stroke_width: String,
}

#[derive(Clone, Debug)]
pub struct RenderedSvg {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct SvgDocument {
    root: Element,
    tree: usvg::Tree,
    shapes: Vec<Shape>,
    rendered: RenderedSvg,
    width: f32,
    height: f32,
}

struct BuiltDocument {
    tree: usvg::Tree,
    shapes: Vec<Shape>,
    rendered: RenderedSvg,
    width: f32,
    height: f32,
}

struct PrepareState {
    used_ids: HashSet<String>,
    assigned_ids: HashSet<String>,
    next_id: usize,
    shapes: Vec<Shape>,
}

impl SvgDocument {
    pub fn new(width: f32, height: f32) -> Result<Self, String> {
        let mut root = Element::new("svg");
        root.attributes.insert(
            "xmlns".to_string(),
            "http://www.w3.org/2000/svg".to_string(),
        );
        root.attributes
            .insert("width".to_string(), format_number(width));
        root.attributes
            .insert("height".to_string(), format_number(height));
        root.attributes.insert(
            "viewBox".to_string(),
            format!("0 0 {} {}", format_number(width), format_number(height)),
        );
        let built = build(&mut root)?;
        Ok(Self::from_built(root, built))
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let source = fs::read_to_string(path.as_ref())
            .map_err(|error| format!("Cannot read {}: {error}", path.as_ref().display()))?;
        Self::from_xml(&source)
    }

    pub fn from_xml(source: &str) -> Result<Self, String> {
        let mut root = Element::parse(source.as_bytes())
            .map_err(|error| format!("Cannot parse XML: {error}"))?;
        if root.name != "svg" {
            return Err("The document root is not an SVG element".to_string());
        }
        let built = build(&mut root)?;
        Ok(Self::from_built(root, built))
    }

    fn from_built(root: Element, built: BuiltDocument) -> Self {
        Self {
            root,
            tree: built.tree,
            shapes: built.shapes,
            rendered: built.rendered,
            width: built.width,
            height: built.height,
        }
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        fs::write(path.as_ref(), self.to_xml()?)
            .map_err(|error| format!("Cannot write {}: {error}", path.as_ref().display()))
    }

    pub fn to_xml(&self) -> Result<String, String> {
        serialize(&self.root)
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    pub fn rendered(&self) -> &RenderedSvg {
        &self.rendered
    }

    pub fn style(&self, id: &str) -> Option<Style> {
        let shape = self.shapes.iter().find(|shape| shape.id == id)?;
        let element = find_element(&self.root, &shape.element_path).ok()?;
        Some(Style {
            fill: presentation_value(element, "fill").unwrap_or_else(|| "#000000".to_string()),
            stroke: presentation_value(element, "stroke").unwrap_or_else(|| "none".to_string()),
            stroke_width: presentation_value(element, "stroke-width")
                .unwrap_or_else(|| "1".to_string()),
        })
    }

    pub fn add_rect_with_style(&mut self, rect: Rect, style: &Style) -> Result<(), String> {
        validate_style(style)?;
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return Err("Rectangle must have a positive size".to_string());
        }
        let mut root = self.root.clone();
        let mut element = new_svg_element(&root, "rect");
        set_attribute(&mut element, "x", format_number(rect.x));
        set_attribute(&mut element, "y", format_number(rect.y));
        set_attribute(&mut element, "width", format_number(rect.width));
        set_attribute(&mut element, "height", format_number(rect.height));
        set_attribute(&mut element, "fill", style.fill.trim());
        set_attribute(&mut element, "stroke", style.stroke.trim());
        set_attribute(&mut element, "stroke-width", style.stroke_width.trim());
        root.children.push(XMLNode::Element(element));
        self.replace_root(root)
    }

    pub fn add_ellipse_with_style(&mut self, rect: Rect, style: &Style) -> Result<(), String> {
        validate_style(style)?;
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return Err("Ellipse must have a positive size".to_string());
        }
        let mut root = self.root.clone();
        let mut element = new_svg_element(&root, "ellipse");
        set_attribute(&mut element, "cx", format_number(rect.x + rect.width / 2.0));
        set_attribute(
            &mut element,
            "cy",
            format_number(rect.y + rect.height / 2.0),
        );
        set_attribute(&mut element, "rx", format_number(rect.width / 2.0));
        set_attribute(&mut element, "ry", format_number(rect.height / 2.0));
        set_attribute(&mut element, "fill", style.fill.trim());
        set_attribute(&mut element, "stroke", style.stroke.trim());
        set_attribute(&mut element, "stroke-width", style.stroke_width.trim());
        root.children.push(XMLNode::Element(element));
        self.replace_root(root)
    }

    pub fn add_line_with_style(
        &mut self,
        start: Point,
        end: Point,
        style: &Style,
    ) -> Result<(), String> {
        validate_style(style)?;
        if start == end {
            return Err("Line must have a non-zero length".to_string());
        }
        let mut root = self.root.clone();
        let mut element = new_svg_element(&root, "line");
        set_attribute(&mut element, "x1", format_number(start.x));
        set_attribute(&mut element, "y1", format_number(start.y));
        set_attribute(&mut element, "x2", format_number(end.x));
        set_attribute(&mut element, "y2", format_number(end.y));
        set_attribute(&mut element, "fill", style.fill.trim());
        set_attribute(&mut element, "stroke", style.stroke.trim());
        set_attribute(&mut element, "stroke-width", style.stroke_width.trim());
        root.children.push(XMLNode::Element(element));
        self.replace_root(root)
    }

    pub fn add_path_with_style(&mut self, points: &[Point], style: &Style) -> Result<(), String> {
        validate_style(style)?;
        if points.len() < 2 {
            return Err("Path must contain at least two points".to_string());
        }
        let mut data = format!(
            "M {} {}",
            format_number(points[0].x),
            format_number(points[0].y)
        );
        for point in &points[1..] {
            data.push_str(&format!(
                " L {} {}",
                format_number(point.x),
                format_number(point.y)
            ));
        }
        let mut root = self.root.clone();
        let mut element = new_svg_element(&root, "path");
        set_attribute(&mut element, "d", data);
        set_attribute(&mut element, "fill", style.fill.trim());
        set_attribute(&mut element, "stroke", style.stroke.trim());
        set_attribute(&mut element, "stroke-width", style.stroke_width.trim());
        set_attribute(&mut element, "stroke-linecap", "round");
        set_attribute(&mut element, "stroke-linejoin", "round");
        root.children.push(XMLNode::Element(element));
        self.replace_root(root)
    }

    pub fn delete_shape(&mut self, id: &str) -> Result<(), String> {
        let shape = self.find_shape(id)?.clone();
        let (index, parent_path) = shape
            .element_path
            .split_last()
            .ok_or_else(|| "Cannot delete the SVG root".to_string())?;
        let mut root = self.root.clone();
        let parent = find_element_mut(&mut root, parent_path)?;
        if parent.children.len() <= *index {
            return Err("Shape no longer exists".to_string());
        }
        parent.children.remove(*index);
        self.replace_root(root)
    }

    pub fn move_layer(&mut self, id: &str, direction: LayerDirection) -> Result<bool, String> {
        let shape = self.find_shape(id)?.clone();
        let (index, parent_path) = shape
            .element_path
            .split_last()
            .ok_or_else(|| "Cannot reorder the SVG root".to_string())?;
        let mut root = self.root.clone();
        let parent = find_element_mut(&mut root, parent_path)?;
        let element_indices: Vec<usize> = parent
            .children
            .iter()
            .enumerate()
            .filter(|(_, node)| matches!(node, XMLNode::Element(_)))
            .map(|(index, _)| index)
            .collect();
        let position = element_indices
            .iter()
            .position(|&candidate| candidate == *index)
            .ok_or_else(|| "Shape is not an element sibling".to_string())?;
        let target_position = match direction {
            LayerDirection::Forward => position
                .checked_add(1)
                .filter(|&next| next < element_indices.len()),
            LayerDirection::Backward => position.checked_sub(1),
            LayerDirection::Front => element_indices.len().checked_sub(1),
            LayerDirection::Back => Some(0),
        };
        let Some(target_position) = target_position else {
            return Ok(false);
        };
        if target_position == position {
            return Ok(false);
        }
        let target_index = element_indices[target_position];
        parent.children.swap(*index, target_index);
        self.replace_root(root)?;
        Ok(true)
    }

    pub fn move_shape(&mut self, id: &str, dx: f32, dy: f32) -> Result<(), String> {
        if dx == 0.0 && dy == 0.0 {
            return Ok(());
        }
        let shape = self.find_shape(id)?.clone();
        let absolute = self
            .tree
            .node_by_id(id)
            .ok_or_else(|| "Shape is not renderable".to_string())?
            .abs_transform();
        let element = find_element(&self.root, &shape.element_path)?;
        let local = local_transform(element)?;
        let absolute = Mat::from_transform(absolute);
        let local_inverse = local
            .inverse()
            .ok_or_else(|| "Shape has a singular transform".to_string())?;
        let parent = absolute.multiply(local_inverse);
        let parent_inverse = parent
            .inverse()
            .ok_or_else(|| "Shape has a singular parent transform".to_string())?;
        let translation = Mat::translation(dx, dy);
        let new_local = parent_inverse
            .multiply(translation)
            .multiply(parent)
            .multiply(local);
        let mut root = self.root.clone();
        let element = find_element_mut(&mut root, &shape.element_path)?;
        if new_local.is_identity() {
            element.attributes.remove("transform");
        } else {
            set_attribute(element, "transform", new_local.to_svg());
        }
        self.replace_root(root)
    }

    pub fn set_bounds(&mut self, id: &str, bounds: Rect) -> Result<(), String> {
        if !bounds.x.is_finite()
            || !bounds.y.is_finite()
            || !bounds.width.is_finite()
            || !bounds.height.is_finite()
            || bounds.width <= 0.0
            || bounds.height <= 0.0
        {
            return Err("Bounds must have finite coordinates and positive size".to_string());
        }
        let shape = self.find_shape(id)?.clone();
        let current = shape
            .bounds
            .ok_or_else(|| "Shape has no readable bounds".to_string())?;
        if current.width <= 0.0 || current.height <= 0.0 {
            return Err("Cannot resize a shape with zero width or height".to_string());
        }
        let absolute = self
            .tree
            .node_by_id(id)
            .ok_or_else(|| "Shape is not renderable".to_string())?
            .abs_transform();
        let absolute = Mat::from_transform(absolute);
        let element = find_element(&self.root, &shape.element_path)?;
        let local = local_transform(element)?;
        let mut root = self.root.clone();

        if absolute.is_identity()
            && local.is_identity()
            && matches!(shape.kind, ShapeKind::Rect | ShapeKind::Ellipse)
        {
            let element = find_element_mut(&mut root, &shape.element_path)?;
            match shape.kind {
                ShapeKind::Rect => {
                    set_attribute(element, "x", format_number(bounds.x));
                    set_attribute(element, "y", format_number(bounds.y));
                    set_attribute(element, "width", format_number(bounds.width));
                    set_attribute(element, "height", format_number(bounds.height));
                }
                ShapeKind::Ellipse => {
                    set_attribute(element, "cx", format_number(bounds.x + bounds.width / 2.0));
                    set_attribute(element, "cy", format_number(bounds.y + bounds.height / 2.0));
                    set_attribute(element, "rx", format_number(bounds.width / 2.0));
                    set_attribute(element, "ry", format_number(bounds.height / 2.0));
                }
                _ => return Err("Unsupported shape geometry".to_string()),
            }
            return self.replace_root(root);
        }

        let local_inverse = local
            .inverse()
            .ok_or_else(|| "Shape has a singular transform".to_string())?;
        let parent = absolute.multiply(local_inverse);
        let parent_inverse = parent
            .inverse()
            .ok_or_else(|| "Shape has a singular parent transform".to_string())?;
        let canvas_transform = Mat::translation(bounds.x, bounds.y)
            .multiply(Mat {
                a: bounds.width / current.width,
                d: bounds.height / current.height,
                ..Mat::identity()
            })
            .multiply(Mat::translation(-current.x, -current.y));
        let new_local = parent_inverse
            .multiply(canvas_transform)
            .multiply(parent)
            .multiply(local);
        let element = find_element_mut(&mut root, &shape.element_path)?;
        if new_local.is_identity() {
            element.attributes.remove("transform");
        } else {
            set_attribute(element, "transform", new_local.to_svg());
        }
        self.replace_root(root)
    }

    pub fn set_style(&mut self, id: &str, style: &Style) -> Result<(), String> {
        validate_style(style)?;
        let shape = self.find_shape(id)?.clone();
        let mut root = self.root.clone();
        let element = find_element_mut(&mut root, &shape.element_path)?;
        set_presentation_attribute(element, "fill", style.fill.trim());
        set_presentation_attribute(element, "stroke", style.stroke.trim());
        set_presentation_attribute(element, "stroke-width", style.stroke_width.trim());
        self.replace_root(root)
    }

    fn find_shape(&self, id: &str) -> Result<&Shape, String> {
        self.shapes
            .iter()
            .find(|shape| shape.id == id)
            .ok_or_else(|| format!("Shape {id} does not exist"))
    }

    fn replace_root(&mut self, mut root: Element) -> Result<(), String> {
        let built = build(&mut root)?;
        self.root = root;
        self.tree = built.tree;
        self.shapes = built.shapes;
        self.rendered = built.rendered;
        self.width = built.width;
        self.height = built.height;
        Ok(())
    }
}

fn build(root: &mut Element) -> Result<BuiltDocument, String> {
    let mut shapes = prepare_shapes(root);
    let xml = serialize(root)?;
    let tree = usvg::Tree::from_str(&xml, &usvg::Options::default())
        .map_err(|error| format!("Cannot parse SVG: {error}"))?;
    for shape in &mut shapes {
        if let Some(node) = tree.node_by_id(&shape.id) {
            shape.bounds = rect_from_usvg(node.abs_bounding_box());
        }
    }
    let size = tree.size();
    let width = size.width();
    let height = size.height();
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err("SVG has an invalid canvas size".to_string());
    }
    let rendered = render_tree(&tree)?;
    Ok(BuiltDocument {
        tree,
        shapes,
        rendered,
        width,
        height,
    })
}

fn render_tree(tree: &usvg::Tree) -> Result<RenderedSvg, String> {
    let size = tree.size();
    let max_dimension = size.width().max(size.height());
    let scale = (2048.0 / max_dimension).min(2.0);
    let width = (size.width() * scale).round().clamp(1.0, 2048.0) as u32;
    let height = (size.height() * scale).round().clamp(1.0, 2048.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "Cannot allocate the SVG preview".to_string())?;
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(RenderedSvg {
        width,
        height,
        rgba: pixmap.data().to_vec(),
    })
}

fn serialize(root: &Element) -> Result<String, String> {
    let mut bytes = Vec::new();
    root.write_with_config(
        &mut bytes,
        xmltree::EmitterConfig::new().write_document_declaration(false),
    )
    .map_err(|error| format!("Cannot serialize SVG: {error}"))?;
    let body =
        String::from_utf8(bytes).map_err(|error| format!("Invalid SVG encoding: {error}"))?;
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{body}"
    ))
}

fn prepare_shapes(root: &mut Element) -> Vec<Shape> {
    let mut state = PrepareState {
        used_ids: HashSet::new(),
        assigned_ids: HashSet::new(),
        next_id: 0,
        shapes: Vec::new(),
    };
    collect_ids(root, &mut state.used_ids);
    collect_shapes(root, &mut Vec::new(), true, &mut state);
    state.shapes
}

fn collect_ids(element: &Element, ids: &mut HashSet<String>) {
    if let Some(id) = element.attributes.get("id") {
        ids.insert(id.clone());
    }
    for node in &element.children {
        if let XMLNode::Element(child) = node {
            collect_ids(child, ids);
        }
    }
}

fn collect_shapes(
    element: &mut Element,
    path: &mut Vec<usize>,
    allowed: bool,
    state: &mut PrepareState,
) {
    for index in 0..element.children.len() {
        let is_element = matches!(element.children[index], XMLNode::Element(_));
        if !is_element {
            continue;
        }
        path.push(index);
        let kind = {
            let child = element.children[index].as_element().unwrap();
            ShapeKind::from_tag(&child.name)
        };
        let child_allowed = {
            let child = element.children[index].as_element().unwrap();
            allowed && !is_non_rendering_container(&child.name)
        };
        if allowed {
            if let Some(kind) = kind {
                let child = element.children[index].as_mut_element().unwrap();
                let id = allocate_shape_id(child, state);
                state.shapes.push(Shape {
                    id,
                    kind,
                    bounds: None,
                    element_path: path.clone(),
                });
            }
        }
        let child = element.children[index].as_mut_element().unwrap();
        collect_shapes(child, path, child_allowed, state);
        path.pop();
    }
}

fn allocate_shape_id(element: &mut Element, state: &mut PrepareState) -> String {
    let existing = element
        .attributes
        .get("id")
        .cloned()
        .filter(|id| !id.is_empty());
    let id = match existing {
        Some(id) if state.assigned_ids.insert(id.clone()) => id,
        _ => loop {
            let id = format!("wected-shape-{}", state.next_id);
            state.next_id += 1;
            if state.used_ids.insert(id.clone()) {
                break id;
            }
        },
    };
    state.used_ids.insert(id.clone());
    state.assigned_ids.insert(id.clone());
    element.attributes.insert("id".to_string(), id.clone());
    id
}

fn is_non_rendering_container(tag: &str) -> bool {
    matches!(
        tag,
        "defs"
            | "clipPath"
            | "mask"
            | "pattern"
            | "marker"
            | "symbol"
            | "linearGradient"
            | "radialGradient"
            | "filter"
            | "style"
            | "script"
            | "metadata"
    )
}

fn new_svg_element(parent: &Element, name: &str) -> Element {
    let mut element = Element::new(name);
    element.namespace = parent.namespace.clone();
    element.prefix = parent.prefix.clone();
    element
}

fn validate_style(style: &Style) -> Result<(), String> {
    let width = style
        .stroke_width
        .trim()
        .parse::<f32>()
        .map_err(|_| "Stroke width must be a number".to_string())?;
    if !width.is_finite() || width < 0.0 {
        return Err("Stroke width must be a non-negative number".to_string());
    }
    Ok(())
}

fn set_attribute(element: &mut Element, name: &str, value: impl Into<String>) {
    element.attributes.insert(name.to_string(), value.into());
}

fn presentation_value(element: &Element, name: &str) -> Option<String> {
    if let Some(value) = element.attributes.get(name) {
        return Some(value.clone());
    }
    let style = element.attributes.get("style")?;
    style.split(';').find_map(|declaration| {
        let (property, value) = declaration.split_once(':')?;
        if property.trim() == name {
            Some(value.trim().to_string())
        } else {
            None
        }
    })
}

fn set_presentation_attribute(element: &mut Element, name: &str, value: &str) {
    set_attribute(element, name, value);
    let old_style = element.attributes.get("style").cloned();
    if let Some(old_style) = old_style {
        let mut declarations: Vec<String> = old_style
            .split(';')
            .filter(|declaration| {
                declaration
                    .split_once(':')
                    .map(|(property, _)| property.trim() != name)
                    .unwrap_or(false)
            })
            .map(|declaration| declaration.trim().to_string())
            .filter(|declaration| !declaration.is_empty())
            .collect();
        declarations.push(format!("{name}: {value}"));
        set_attribute(element, "style", declarations.join("; "));
    }
}

fn find_element<'a>(root: &'a Element, path: &[usize]) -> Result<&'a Element, String> {
    let mut current = root;
    for &index in path {
        current = current
            .children
            .get(index)
            .and_then(XMLNode::as_element)
            .ok_or_else(|| "Shape path is invalid".to_string())?;
    }
    Ok(current)
}

fn find_element_mut<'a>(root: &'a mut Element, path: &[usize]) -> Result<&'a mut Element, String> {
    let mut current = root;
    for &index in path {
        current = current
            .children
            .get_mut(index)
            .and_then(XMLNode::as_mut_element)
            .ok_or_else(|| "Shape path is invalid".to_string())?;
    }
    Ok(current)
}

fn rect_from_usvg(rect: usvg::Rect) -> Option<Rect> {
    Rect::new(rect.x(), rect.y(), rect.width(), rect.height())
}

fn local_transform(element: &Element) -> Result<Mat, String> {
    let transform = element.attributes.get("transform").cloned();
    match transform.as_deref() {
        None | Some("") | Some("none") => return Ok(Mat::identity()),
        _ => {}
    }
    let transform = transform.unwrap();
    let escaped = escape_attribute(&transform);
    let source = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><rect id=\"wected-transform-probe\" width=\"1\" height=\"1\" transform=\"{escaped}\"/></svg>"
    );
    let tree = usvg::Tree::from_str(&source, &usvg::Options::default())
        .map_err(|error| format!("Cannot read shape transform: {error}"))?;
    let node = tree
        .node_by_id("wected-transform-probe")
        .ok_or_else(|| "Cannot read shape transform".to_string())?;
    Ok(Mat::from_transform(node.abs_transform()))
}

fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Mat {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

impl Mat {
    fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    fn translation(x: f32, y: f32) -> Self {
        Self {
            e: x,
            f: y,
            ..Self::identity()
        }
    }

    fn from_transform(transform: usvg::Transform) -> Self {
        Self {
            a: transform.sx,
            b: transform.ky,
            c: transform.kx,
            d: transform.sy,
            e: transform.tx,
            f: transform.ty,
        }
    }

    fn multiply(self, other: Self) -> Self {
        Self {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            e: self.a * other.e + self.c * other.f + self.e,
            f: self.b * other.e + self.d * other.f + self.f,
        }
    }

    fn inverse(self) -> Option<Self> {
        let determinant = self.a * self.d - self.b * self.c;
        if determinant.abs() < f32::EPSILON || !determinant.is_finite() {
            return None;
        }
        let a = self.d / determinant;
        let b = -self.b / determinant;
        let c = -self.c / determinant;
        let d = self.a / determinant;
        let e = (self.c * self.f - self.d * self.e) / determinant;
        let f = (self.b * self.e - self.a * self.f) / determinant;
        Some(Self { a, b, c, d, e, f })
    }

    fn is_identity(self) -> bool {
        (self.a - 1.0).abs() < 0.00001
            && self.b.abs() < 0.00001
            && self.c.abs() < 0.00001
            && (self.d - 1.0).abs() < 0.00001
            && self.e.abs() < 0.00001
            && self.f.abs() < 0.00001
    }

    fn to_svg(self) -> String {
        format!(
            "matrix({} {} {} {} {} {})",
            format_number(self.a),
            format_number(self.b),
            format_number(self.c),
            format_number(self.d),
            format_number(self.e),
            format_number(self.f)
        )
    }
}

fn format_number(value: f32) -> String {
    let value = if value.abs() < 0.0000005 { 0.0 } else { value };
    let formatted = format!("{value:.6}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASIC_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" viewBox="0 0 100 80"><metadata>keep me</metadata><rect id="box" x="10" y="10" width="20" height="15" fill="#ff0000"/><text x="1" y="2">label</text></svg>"##;

    fn root_ids(document: &SvgDocument) -> Vec<String> {
        document
            .root
            .children
            .iter()
            .filter_map(|node| {
                let element = node.as_element()?;
                element.attributes.get("id").cloned()
            })
            .collect()
    }

    fn assert_rect_near(actual: Rect, expected: Rect) {
        assert!(
            (actual.x - expected.x).abs() < 0.05,
            "x: {actual:?} != {expected:?}"
        );
        assert!(
            (actual.y - expected.y).abs() < 0.05,
            "y: {actual:?} != {expected:?}"
        );
        assert!(
            (actual.width - expected.width).abs() < 0.05,
            "width: {actual:?} != {expected:?}"
        );
        assert!(
            (actual.height - expected.height).abs() < 0.05,
            "height: {actual:?} != {expected:?}"
        );
    }

    #[test]
    fn parses_editable_shapes_and_preserves_other_elements() {
        let document = SvgDocument::from_xml(BASIC_SVG).unwrap();
        assert_eq!(document.shapes().len(), 1);
        assert_eq!(document.shapes()[0].id, "box");
        let bounds = document.shapes()[0].bounds.unwrap();
        assert!((bounds.x - 10.0).abs() < 0.01);
        assert!((bounds.y - 10.0).abs() < 0.01);
        let xml = document.to_xml().unwrap();
        assert!(xml.contains("<metadata>keep me</metadata>"));
        assert!(xml.contains("<text"));
    }

    #[test]
    fn moves_a_shape_in_canvas_coordinates() {
        let mut document = SvgDocument::from_xml(BASIC_SVG).unwrap();
        document.move_shape("box", 7.0, 9.0).unwrap();
        let bounds = document.shapes()[0].bounds.unwrap();
        assert!((bounds.x - 17.0).abs() < 0.01);
        assert!((bounds.y - 19.0).abs() < 0.01);
    }

    #[test]
    fn moves_a_path_inside_a_transformed_group() {
        let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><g transform="translate(10 20) scale(2)"><path id="path" d="M 1 1 L 11 1 L 11 11 Z" fill="#00ff00"/></g></svg>"##;
        let mut document = SvgDocument::from_xml(source).unwrap();
        let before = document.shapes()[0].bounds.unwrap();
        document.move_shape("path", 5.0, 7.0).unwrap();
        let after = document.shapes()[0].bounds.unwrap();
        assert!((after.x - before.x - 5.0).abs() < 0.05);
        assert!((after.y - before.y - 7.0).abs() < 0.05);
    }

    #[test]
    fn adds_a_shape_and_reopens_the_document() {
        let mut document = SvgDocument::new(200.0, 100.0).unwrap();
        let style = Style {
            fill: "#123456".to_string(),
            stroke: "#abcdef".to_string(),
            stroke_width: "2".to_string(),
        };
        document
            .add_rect_with_style(Rect::new(10.0, 20.0, 30.0, 40.0).unwrap(), &style)
            .unwrap();
        assert_eq!(document.shapes().len(), 1);
        let xml = document.to_xml().unwrap();
        let reopened = SvgDocument::from_xml(&xml).unwrap();
        assert_eq!(reopened.shapes().len(), 1);
        assert_eq!(reopened.shapes()[0].kind, ShapeKind::Rect);
        let style = reopened.style(&reopened.shapes()[0].id).unwrap();
        assert_eq!(style.fill, "#123456");
        assert_eq!(style.stroke, "#abcdef");
        assert_eq!(style.stroke_width, "2");
    }

    #[test]
    fn changes_the_color_of_an_existing_shape() {
        let mut document = SvgDocument::from_xml(BASIC_SVG).unwrap();
        let style = Style {
            fill: "#00ff00".to_string(),
            stroke: "#0000ff".to_string(),
            stroke_width: "3".to_string(),
        };
        document.set_style("box", &style).unwrap();
        let saved_style = document.style("box").unwrap();
        assert_eq!(saved_style.fill, "#00ff00");
        assert_eq!(saved_style.stroke, "#0000ff");
        assert_eq!(saved_style.stroke_width, "3");
    }

    #[test]
    fn reorders_svg_elements_without_adding_layer_metadata() {
        let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect id="a" width="10" height="10"/><metadata>keep</metadata><rect id="b" width="10" height="10"/><rect id="c" width="10" height="10"/></svg>"##;
        let mut document = SvgDocument::from_xml(source).unwrap();

        assert!(document.move_layer("b", LayerDirection::Forward).unwrap());
        assert_eq!(root_ids(&document).join(","), "a,c,b");
        assert!(document
            .to_xml()
            .unwrap()
            .contains("<metadata>keep</metadata>"));

        assert!(document.move_layer("b", LayerDirection::Backward).unwrap());
        assert_eq!(root_ids(&document).join(","), "a,b,c");

        assert!(document.move_layer("a", LayerDirection::Front).unwrap());
        assert_eq!(root_ids(&document).join(","), "c,b,a");

        assert!(document.move_layer("a", LayerDirection::Back).unwrap());
        assert_eq!(root_ids(&document).join(","), "a,b,c");
        assert!(!document.move_layer("a", LayerDirection::Back).unwrap());
    }

    #[test]
    fn sets_rectangle_bounds_and_rejects_invalid_size() {
        let mut document = SvgDocument::from_xml(BASIC_SVG).unwrap();
        let expected = Rect::new(30.0, 40.0, 50.0, 60.0).unwrap();
        document.set_bounds("box", expected).unwrap();
        assert_rect_near(document.shapes()[0].bounds.unwrap(), expected);
        let element = find_element(&document.root, &document.shapes()[0].element_path).unwrap();
        assert_eq!(element.attributes.get("x").map(String::as_str), Some("30"));
        assert_eq!(element.attributes.get("y").map(String::as_str), Some("40"));
        assert_eq!(
            element.attributes.get("width").map(String::as_str),
            Some("50")
        );
        assert_eq!(
            element.attributes.get("height").map(String::as_str),
            Some("60")
        );
        assert!(document
            .set_bounds("box", Rect::new(0.0, 0.0, 0.0, 10.0).unwrap())
            .is_err());
    }

    #[test]
    fn sets_ellipse_bounds() {
        let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><ellipse id="ellipse" cx="20" cy="30" rx="10" ry="5"/></svg>"##;
        let mut document = SvgDocument::from_xml(source).unwrap();
        let expected = Rect::new(40.0, 50.0, 30.0, 20.0).unwrap();
        document.set_bounds("ellipse", expected).unwrap();
        assert_rect_near(document.shapes()[0].bounds.unwrap(), expected);
        let element = find_element(&document.root, &document.shapes()[0].element_path).unwrap();
        assert_eq!(element.attributes.get("cx").map(String::as_str), Some("55"));
        assert_eq!(element.attributes.get("cy").map(String::as_str), Some("60"));
        assert_eq!(element.attributes.get("rx").map(String::as_str), Some("15"));
        assert_eq!(element.attributes.get("ry").map(String::as_str), Some("10"));
    }

    #[test]
    fn sets_bounds_inside_a_transformed_group() {
        let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><g transform="translate(10 20)"><rect id="box" x="1" y="2" width="3" height="4"/></g></svg>"##;
        let mut document = SvgDocument::from_xml(source).unwrap();
        let expected = Rect::new(50.0, 60.0, 6.0, 8.0).unwrap();
        document.set_bounds("box", expected).unwrap();
        assert_rect_near(document.shapes()[0].bounds.unwrap(), expected);
    }

    #[test]
    fn matrix_inverse_restores_identity() {
        let matrix = Mat {
            a: 2.0,
            b: 0.5,
            c: -1.0,
            d: 3.0,
            e: 10.0,
            f: -4.0,
        };
        let identity = matrix.multiply(matrix.inverse().unwrap());
        assert!(identity.is_identity());
    }
}
