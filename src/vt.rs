use libghostty_vt::{
    Terminal,
    render::{CellIterator, RenderState, RowIterator},
};

use crate::grid::{Cell, Grid};

/// Pulls render state out of a `libghostty_vt::Terminal` and pushes it into
/// a parser-agnostic [`Grid`].
///
/// This is the only place in the codebase that knows about
/// `libghostty_vt`'s render/row/cell iterator API; swapping to a different
/// VT parser means replacing this adapter, not `Grid`.
pub struct VtAdapter {
    render_state: RenderState<'static>,
    rows: RowIterator<'static>,
    cells: CellIterator<'static>,
}

impl VtAdapter {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            render_state: RenderState::new()?,
            rows: RowIterator::new()?,
            cells: CellIterator::new()?,
        })
    }

    /// Refresh `grid` from the current state of `terminal`.
    pub fn sync(
        &mut self,
        terminal: &Terminal<'static, 'static>,
        grid: &mut Grid,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let snapshot = self.render_state.update(terminal)?;

        let width = snapshot.cols()?;
        let height = snapshot.rows()?;
        let colors = snapshot.colors()?;

        grid.resize(width, height);

        let cursor = snapshot
            .cursor_visible()?
            .then(|| snapshot.cursor_viewport().ok().flatten())
            .flatten()
            .map(|c| (c.x, c.y));
        grid.set_cursor(cursor);

        let mut row_iter = self.rows.update(&snapshot)?;
        let mut grapheme_buf = String::new();
        let mut y: u16 = 0;

        while let Some(row) = row_iter.next() {
            if row.dirty()? {
                let mut cell_iter = self.cells.update(row)?;
                let mut x: u16 = 0;

                while let Some(cell) = cell_iter.next() {
                    grapheme_buf.clear();
                    cell.graphemes_utf8(&mut grapheme_buf)?;

                    grid.set_cell(
                        x,
                        y,
                        Cell {
                            text: grapheme_buf.clone(),
                            fg: cell.fg_color()?.unwrap_or(colors.foreground),
                            bg: cell.bg_color()?.unwrap_or(colors.background),
                            style: cell.style()?,
                        },
                    );

                    x += 1;
                }

                row.set_dirty(false)?;
            }

            y += 1;
        }

        Ok(())
    }
}
