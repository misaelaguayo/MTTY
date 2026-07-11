use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct CellStyle {
    pub bold: bool,
    pub italic: bool,
    pub faint: bool,
    pub blink: bool,
    pub inverse: bool,
    pub invisible: bool,
    pub strikethrough: bool,
    pub overline: bool,
    pub underline: Underline,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Cell {
    pub text: String,
    pub fg: RgbColor,
    pub bg: RgbColor,
    pub style: CellStyle,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            text: String::new(),
            fg: RgbColor::default(),
            bg: RgbColor::default(),
            style: CellStyle::default(),
        }
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[derive(Default, Serialize, Deserialize)]
pub struct Grid {
    pub width: u16,
    pub height: u16,
    cells: Vec<Cell>,
    cursor: Option<(u16, u16)>,
}

impl Grid {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resize the grid, clearing all cells if the dimensions changed.
    pub fn resize(&mut self, width: u16, height: u16) {
        if width == self.width && height == self.height {
            return;
        }

        self.width = width;
        self.height = height;
        self.cells = vec![Cell::default(); width as usize * height as usize];
    }

    pub fn set_cursor(&mut self, cursor: Option<(u16, u16)>) {
        self.cursor = cursor;
    }

    pub fn set_cell(&mut self, x: u16, y: u16, cell: Cell) {
        if let Some(dst) = self.cells.get_mut(y as usize * self.width as usize + x as usize) {
            *dst = cell;
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl Grid {
    /// Build a grid from a JSON snapshot (see `TerminalSnapshot`/`Grid`'s
    /// `Serialize` impl on the native side).
    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(json: &str) -> Result<Grid, JsValue> {
        serde_json::from_str(json).map_err(|e| JsValue::from(e.to_string()))
    }

    /// Serialize the grid into a JS value for rendering in the browser.
    #[wasm_bindgen(js_name = getGrid)]
    pub fn get_grid(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(self).map_err(|e| JsValue::from(e.to_string()))
    }
}
