use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// Only worth diffing when less than this fraction of rows changed;
/// otherwise a full grid is cheaper to send than a row-by-row diff.
const FULL_REDRAW_RATIO: f32 = 0.5;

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

/// A single changed row, as sent/received in [`GridUpdate::Rows`].
#[derive(Clone, Serialize, Deserialize)]
pub struct RowUpdate {
    pub y: u16,
    pub cells: Vec<Cell>,
}

/// Wire protocol between a `Grid` producer (e.g. the native PTY/VT loop) and
/// a `Grid` consumer (e.g. the browser, over WebSocket). A `Full` update is
/// self-contained; a `Rows` update must be applied on top of prior state.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GridUpdate {
    Full {
        width: u16,
        height: u16,
        cells: Vec<Cell>,
        cursor: Option<(u16, u16)>,
    },
    Rows {
        cursor: Option<(u16, u16)>,
        rows: Vec<RowUpdate>,
    },
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[derive(Default, Serialize, Deserialize)]
pub struct Grid {
    pub width: u16,
    pub height: u16,
    cells: Vec<Cell>,
    cursor: Option<(u16, u16)>,
    /// Rows changed since the last `diff_update`/`take_dirty_rows`. Bookkeeping
    /// only, not part of the wire format.
    #[serde(skip)]
    dirty_rows: Vec<bool>,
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
        self.dirty_rows = vec![true; height as usize];
    }

    pub fn set_cursor(&mut self, cursor: Option<(u16, u16)>) {
        if let Some((_, y)) = self.cursor {
            self.mark_row_dirty(y);
        }
        if let Some((_, y)) = cursor {
            self.mark_row_dirty(y);
        }
        self.cursor = cursor;
    }

    pub fn set_cell(&mut self, x: u16, y: u16, cell: Cell) {
        if let Some(dst) = self.cells.get_mut(y as usize * self.width as usize + x as usize) {
            *dst = cell;
            self.mark_row_dirty(y);
        }
    }

    fn mark_row_dirty(&mut self, y: u16) {
        if let Some(flag) = self.dirty_rows.get_mut(y as usize) {
            *flag = true;
        }
    }

    fn clear_dirty(&mut self) {
        for flag in self.dirty_rows.iter_mut() {
            *flag = false;
        }
    }

    fn row_cells(&self, y: u16) -> Vec<Cell> {
        let start = y as usize * self.width as usize;
        let end = start + self.width as usize;
        self.cells[start..end].to_vec()
    }

    /// Build a self-contained snapshot of the whole grid. Doesn't touch
    /// dirty state, so it's safe to call at any time (e.g. for a new
    /// consumer that needs a baseline).
    pub fn full_update(&self) -> GridUpdate {
        GridUpdate::Full {
            width: self.width,
            height: self.height,
            cells: self.cells.clone(),
            cursor: self.cursor,
        }
    }

    /// Build an update from rows changed since the last call, clearing
    /// dirty state. Falls back to a full update if too much of the grid
    /// changed to make a diff worthwhile.
    pub fn diff_update(&mut self) -> GridUpdate {
        let dirty_count = self.dirty_rows.iter().filter(|d| **d).count();

        if self.dirty_rows.is_empty()
            || dirty_count as f32 > self.height as f32 * FULL_REDRAW_RATIO
        {
            self.clear_dirty();
            return self.full_update();
        }

        let rows = (0..self.height)
            .filter(|&y| self.dirty_rows[y as usize])
            .map(|y| RowUpdate {
                y,
                cells: self.row_cells(y),
            })
            .collect();

        self.clear_dirty();

        GridUpdate::Rows {
            cursor: self.cursor,
            rows,
        }
    }

    /// Apply an update received from a producer, marking affected rows
    /// dirty in the process (so a consumer can call `take_dirty_rows`
    /// afterwards to know what to redraw).
    pub fn apply_update(&mut self, update: GridUpdate) {
        match update {
            GridUpdate::Full {
                width,
                height,
                cells,
                cursor,
            } => {
                self.width = width;
                self.height = height;
                self.cells = cells;
                self.dirty_rows = vec![true; height as usize];
                self.cursor = cursor;
            }
            GridUpdate::Rows { cursor, rows } => {
                for row in rows {
                    for (x, cell) in row.cells.into_iter().enumerate() {
                        self.set_cell(x as u16, row.y, cell);
                    }
                }
                self.set_cursor(cursor);
            }
        }
    }

    /// Rows changed since the last call, clearing dirty state.
    pub fn take_dirty_rows(&mut self) -> Vec<u16> {
        let rows = (0..self.height)
            .filter(|&y| self.dirty_rows[y as usize])
            .collect();
        self.clear_dirty();
        rows
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl Grid {
    #[wasm_bindgen(constructor)]
    pub fn new_for_js() -> Grid {
        Grid::new()
    }

    /// Serialize the grid into a JS value for rendering in the browser.
    #[wasm_bindgen(js_name = getGrid)]
    pub fn get_grid(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(self).map_err(|e| JsValue::from(e.to_string()))
    }

    /// Apply a `GridUpdate` JSON message received from the server. Returns
    /// `true` if it was a full update (so the caller knows to force a full
    /// re-render rather than relying on `takeDirtyRows`).
    #[wasm_bindgen(js_name = applyJson)]
    pub fn apply_json(&mut self, json: &str) -> Result<bool, JsValue> {
        let update: GridUpdate =
            serde_json::from_str(json).map_err(|e| JsValue::from(e.to_string()))?;
        let was_full = matches!(update, GridUpdate::Full { .. });
        self.apply_update(update);
        Ok(was_full)
    }

    /// Rows changed since the last call, clearing dirty state.
    #[wasm_bindgen(js_name = takeDirtyRows)]
    pub fn take_dirty_rows_js(&mut self) -> Vec<u16> {
        self.take_dirty_rows()
    }
}
