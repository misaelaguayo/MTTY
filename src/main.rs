pub mod font;
pub mod pty;
pub mod vt;
pub mod window;
pub mod ws;

use std::os::fd::AsFd;
use std::sync::{Arc, Mutex};

use libghostty_vt::{Terminal as VtTerminal, TerminalOptions};
use mtty_grid::Grid;
use pty::Pty;
use rustix::{
    event::{poll, PollFd, PollFlags, Timespec},
    fs::Secs,
    io::{read, Errno},
};
use tokio::sync::{broadcast, mpsc};
use vt::VtAdapter;

/// Default cell pixel size, used for PTY winsize reports and libghostty's
/// pixel-based size queries. Not derived from any real font metrics yet.
const CELL_WIDTH_PX: u16 = 8;
const CELL_HEIGHT_PX: u16 = 16;

const DEFAULT_COLS: u16 = 80;
const DEFAULT_ROWS: u16 = 24;

const LISTEN_ADDR: &str = "127.0.0.1:7681";

/// A message from a client (native or web) to the running terminal.
pub enum TermCommand {
    Input(Vec<u8>),
    Resize { cols: u16, rows: u16 },
}

struct Terminal {
    pty: Pty,
    vt: VtTerminal<'static, 'static>,
    vt_adapter: VtAdapter,
    grid: Arc<Mutex<Grid>>,
    cmd_rx: mpsc::UnboundedReceiver<TermCommand>,
    update_tx: broadcast::Sender<String>,
}

impl Terminal {
    pub fn new(
        pty: Pty,
        cols: u16,
        rows: u16,
        grid: Arc<Mutex<Grid>>,
        cmd_rx: mpsc::UnboundedReceiver<TermCommand>,
        update_tx: broadcast::Sender<String>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let vt = VtTerminal::new(TerminalOptions {
            cols,
            rows,
            max_scrollback: 0,
        })?;
        let vt_adapter = VtAdapter::new()?;

        Ok(Terminal {
            pty,
            vt,
            vt_adapter,
            grid,
            cmd_rx,
            update_tx,
        })
    }

    /// Runs the PTY/VT loop until the child process exits. Blocking; meant
    /// to run on its own OS thread.
    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let mut buf = [0u8; 4096];

        loop {
            if let Err(e) = poll(
                &mut [PollFd::new(&self.pty.parent, PollFlags::IN)],
                Some(&Timespec {
                    tv_sec: Secs::from(0),
                    tv_nsec: 8_000_000, // 8ms, so queued TermCommands are picked up promptly
                }),
            ) {
                eprintln!("Polling error: {e}");
                continue;
            }

            let mut changed = false;

            loop {
                match read(&self.pty.parent, &mut buf) {
                    Ok(0) | Err(Errno::AGAIN) => break,
                    Ok(n) => {
                        self.vt.vt_write(&buf[..n]);
                        changed = true;
                    }
                    Err(e) => {
                        eprintln!("Read error: {e}");
                        return Ok(());
                    }
                }
            }

            while let Ok(cmd) = self.cmd_rx.try_recv() {
                match cmd {
                    TermCommand::Input(data) => {
                        pty::write_to_raw_fd(self.pty.parent.as_fd(), &data);
                    }
                    TermCommand::Resize { cols, rows } => {
                        pty::resize_pty(
                            self.pty.parent.as_fd(),
                            cols,
                            rows,
                            CELL_WIDTH_PX,
                            CELL_HEIGHT_PX,
                        );
                        if let Err(e) = self.vt.resize(
                            cols,
                            rows,
                            CELL_WIDTH_PX as u32,
                            CELL_HEIGHT_PX as u32,
                        ) {
                            eprintln!("VT resize error: {e}");
                        }
                        changed = true;
                    }
                }
            }

            if changed {
                let update = {
                    let mut grid = self.grid.lock().expect("grid mutex poisoned");
                    self.vt_adapter.sync(&self.vt, &mut grid)?;
                    grid.diff_update()
                };

                if let Ok(json) = serde_json::to_string(&update) {
                    // Ignore send errors: they just mean no client is connected.
                    let _ = self.update_tx.send(json);
                }
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let pty = Pty::pty_spawn(DEFAULT_COLS, DEFAULT_ROWS, CELL_WIDTH_PX, CELL_HEIGHT_PX)?;

    let grid = Arc::new(Mutex::new(Grid::new()));
    let (update_tx, _) = broadcast::channel::<String>(256);
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<TermCommand>();

    let thread_grid = grid.clone();
    let thread_update_tx = update_tx.clone();
    std::thread::spawn(move || {
        let mut terminal = Terminal::new(
            pty,
            DEFAULT_COLS,
            DEFAULT_ROWS,
            thread_grid,
            cmd_rx,
            thread_update_tx,
        )
        .expect("Failed to create terminal");

        if let Err(e) = terminal.run() {
            eprintln!("Terminal loop exited: {e}");
        }

        // Single-session dev tool: once the shell exits, there's nothing
        // left to serve.
        std::process::exit(0);
    });

    ws::serve(LISTEN_ADDR, grid, update_tx, cmd_tx).await
}
