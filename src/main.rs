pub mod font;
pub mod pty;
pub mod vt;
pub mod window;

use std::io::{self, Write};

use libghostty_vt::{Terminal as VtTerminal, TerminalOptions};
use mtty_grid::Grid;
use pty::Pty;
use rustix::{
    event::{poll, PollFd, PollFlags, Timespec},
    fs::Secs,
    io::{read, Errno},
};
use vt::VtAdapter;

struct Terminal {
    pty: Pty,
    vt: VtTerminal<'static, 'static>,
    vt_adapter: VtAdapter,
    grid: Grid,
}

impl Terminal {
    pub fn new(pty: Pty, cols: u16, rows: u16) -> Result<Self, Box<dyn std::error::Error>> {
        let vt = VtTerminal::new(TerminalOptions {
            cols,
            rows,
            max_scrollback: 0,
        })?;
        let vt_adapter = VtAdapter::new()?;
        let grid = Grid::new();

        Ok(Terminal {
            pty,
            vt,
            vt_adapter,
            grid,
        })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let mut buf = [0u8; 4096];

        loop {
            if let Err(e) = poll(
                &mut [PollFd::new(&self.pty.parent, PollFlags::IN)],
                Some(&Timespec {
                    tv_sec: Secs::from(1),
                    tv_nsec: 0,
                }),
            ) {
                eprintln!("Polling error: {e}");
                continue;
            }

            let mut read_any = false;

            loop {
                match read(&self.pty.parent, &mut buf) {
                    Ok(0) | Err(Errno::AGAIN) => break,
                    Ok(n) => {
                        io::stdout().flush().ok();
                        self.vt.vt_write(&buf[..n]);
                        read_any = true;
                    }
                    Err(e) => {
                        eprintln!("Read error: {e}");
                        break;
                    }
                }
            }

            if read_any {
                self.vt_adapter.sync(&self.vt, &mut self.grid)?;
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pty = Pty::pty_spawn(80, 24, 8, 16)?;
    let mut terminal = Terminal::new(pty, 80, 24)?;

    terminal.run()?;

    Ok(())
}
