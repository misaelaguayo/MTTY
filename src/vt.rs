use libghostty_vt::{
    Terminal,
    render::{CellIterator, RenderState, RowIterator},
    style,
};

use crate::grid::{Cell, CellStyle, Grid, RgbColor, Underline};

impl From<style::RgbColor> for RgbColor {
    fn from(value: style::RgbColor) -> Self {
        Self { r: value.r, g: value.g, b: value.b }
    }
}

impl From<style::Underline> for Underline {
    fn from(value: style::Underline) -> Self {
        match value {
            style::Underline::None => Self::None,
            style::Underline::Single => Self::Single,
            style::Underline::Double => Self::Double,
            style::Underline::Curly => Self::Curly,
            style::Underline::Dotted => Self::Dotted,
            style::Underline::Dashed => Self::Dashed,
            _ => Self::None,
        }
    }
}

impl From<style::Style> for CellStyle {
    fn from(value: style::Style) -> Self {
        Self {
            bold: value.bold,
            italic: value.italic,
            faint: value.faint,
            blink: value.blink,
            inverse: value.inverse,
            invisible: value.invisible,
            strikethrough: value.strikethrough,
            overline: value.overline,
            underline: value.underline.into(),
        }
    }
}

/// Pulls render state out of a `libghostty_vt::Terminal` and pushes it into
/// a parser-agnostic [`Grid`].
///
/// This is the only place in the codebase that knows about
/// `libghostty_vt`'s render/row/cell iterator API and types; swapping to a
/// different VT parser means replacing this adapter, not `Grid`.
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
                            fg: cell.fg_color()?.unwrap_or(colors.foreground).into(),
                            bg: cell.bg_color()?.unwrap_or(colors.background).into(),
                            style: cell.style()?.into(),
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
