use libghostty_vt::style::{RgbColor, Style};

/// A single rendered cell: its text and resolved visual attributes.
#[derive(Debug, Clone)]
pub struct Cell {
    pub text: String,
    pub fg: RgbColor,
    pub bg: RgbColor,
    pub style: Style,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            text: String::new(),
            fg: RgbColor::default(),
            bg: RgbColor::default(),
            style: Style::default(),
        }
    }
}

#[derive(Default)]
pub struct Grid {
    pub width: u16,
    pub height: u16,
    pub cells: Vec<Cell>,
    pub cursor: Option<(u16, u16)>,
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
