pub mod font;
pub mod pty;
pub mod window;

use std::io::{self, Write};

use libghostty_vt::{Terminal as VtTerminal, TerminalOptions};
use pty::Pty;
use rustix::{
    event::{poll, PollFd, PollFlags, Timespec},
    fs::Secs,
    io::{read, Errno},
};

struct Terminal {
    pty: Pty,
    vt: VtTerminal<'static, 'static>,
}

impl Terminal {
    pub fn new(pty: Pty, cols: u16, rows: u16) -> Result<Self, Box<dyn std::error::Error>> {
        let vt = VtTerminal::new(TerminalOptions {
            cols,
            rows,
            max_scrollback: 0,
        })?;

        Ok(Terminal { pty, vt })
    }

    pub fn run(&mut self) {
        let mut buf = [0u8; 4096];

        loop {
            if let Err(e) = poll(
                &mut [PollFd::new(&self.pty.parent, PollFlags::IN)],
                Some(&Timespec { tv_sec: Secs::from(1), tv_nsec: 0 }),
            ) {
                eprintln!("Polling error: {e}");
                continue;
            }

            loop {
                match read(&self.pty.parent, &mut buf) {
                    Ok(0) | Err(Errno::AGAIN) => break,
                    Ok(n) => {
                        print!("{}", String::from_utf8_lossy(&buf[..n]));
                        io::stdout().flush().ok();
                        self.vt.vt_write(&buf[..n]);
                    }
                    Err(e) => {
                        eprintln!("Read error: {e}");
                        break;
                    }
                }
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pty = Pty::pty_spawn(80, 24, 8, 16)?;
    let mut terminal = Terminal::new(pty, 80, 24)?;

    terminal.run();

    Ok(())
}
