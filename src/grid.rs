use libghostty_vt::{
    Terminal,
    render::{CellIterator, RenderState, RowIterator},
    style::{RgbColor, Style},
};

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

/// A flat snapshot of a terminal's visible screen, refreshed from
/// `libghostty_vt`'s render state on each [`Grid::update`] call.
pub struct Grid {
    pub width: u16,
    pub height: u16,
    pub cells: Vec<Cell>,
    pub cursor: Option<(u16, u16)>,
    render_state: RenderState<'static>,
    rows: RowIterator<'static>,
    cells_iter: CellIterator<'static>,
}

impl Grid {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            width: 0,
            height: 0,
            cells: Vec::new(),
            cursor: None,
            render_state: RenderState::new()?,
            rows: RowIterator::new()?,
            cells_iter: CellIterator::new()?,
        })
    }

    /// Refresh this grid from the current state of `terminal`.
    pub fn update(
        &mut self,
        terminal: &Terminal<'static, 'static>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let snapshot = self.render_state.update(terminal)?;

        let width = snapshot.cols()?;
        let height = snapshot.rows()?;
        let colors = snapshot.colors()?;

        if width != self.width || height != self.height {
            self.width = width;
            self.height = height;
            self.cells = vec![Cell::default(); width as usize * height as usize];
        }

        self.cursor = snapshot
            .cursor_visible()?
            .then(|| snapshot.cursor_viewport().ok().flatten())
            .flatten()
            .map(|c| (c.x, c.y));

        let mut row_iter = self.rows.update(&snapshot)?;
        let mut grapheme_buf = String::new();
        let mut y: u16 = 0;

        while let Some(row) = row_iter.next() {
            if row.dirty()? {
                let mut cell_iter = self.cells_iter.update(row)?;
                let mut x: u16 = 0;

                while let Some(cell) = cell_iter.next() {
                    grapheme_buf.clear();
                    cell.graphemes_utf8(&mut grapheme_buf)?;

                    if let Some(dst) = self.cells.get_mut(y as usize * width as usize + x as usize)
                    {
                        dst.text.clear();
                        dst.text.push_str(&grapheme_buf);
                        dst.fg = cell.fg_color()?.unwrap_or(colors.foreground);
                        dst.bg = cell.bg_color()?.unwrap_or(colors.background);
                        dst.style = cell.style()?;
                    }

                    x += 1;
                }

                row.set_dirty(false)?;
            }

            y += 1;
        }

        Ok(())
    }
}
