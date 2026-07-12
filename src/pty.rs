use std::{
    env,
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
        unix::process::CommandExt,
    },
    process::Command,
};

use rustix::{
    fs::{fcntl_getfl, fcntl_setfl, OFlags},
    io::{write, Errno},
    termios,
};
use rustix_openpty::{login_tty, openpty};

pub struct Pty {
    pub parent: OwnedFd,
}

impl Pty {
    pub fn pty_spawn(
        cols: u16,
        rows: u16,
        cell_width: u16,
        cell_height: u16,
    ) -> Result<Pty, Box<dyn std::error::Error>> {
        let winsize = termios::Winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: cols * cell_width,
            ws_ypixel: rows * cell_height,
        };

        let pty = openpty(None, Some(&winsize))?;
        let (parent, child) = (pty.controller, pty.user);

        let child_stdin = child.try_clone()?;
        let child_stdout = child.try_clone()?;
        let child_stderr = child.try_clone()?;

        let raw_child_fd = child.as_raw_fd();

        let shell = env::var("SHELL")?;

        let mut command = Command::new(shell);
        command
            .stdin(child_stdin)
            .stdout(child_stdout)
            .stderr(child_stderr);

        unsafe {
            command.pre_exec(move || {
                let child_fd = OwnedFd::from_raw_fd(raw_child_fd);
                login_tty(child_fd).map_err(|e| e.into())
            });
        }

        match command.spawn() {
            Ok(child) => {
                // this allows read to return immediately and not block drawing
                set_nonblocking(&parent)?;
                drop(child);
                Ok(Pty { parent })
            }
            Err(e) => Err(e)?,
        }
    }
}

fn set_nonblocking<F: AsFd>(file_like: &F) -> Result<(), rustix::io::Errno> {
    let fd = file_like.as_fd();

    // 1. Get the current file status flags
    let mut flags = fcntl_getfl(fd)?;

    // 2. Insert O_NONBLOCK into the existing flags
    flags.insert(OFlags::NONBLOCK);

    // 3. Set the updated flags back to the file descriptor
    fcntl_setfl(fd, flags)?;

    Ok(())
}

/// Write raw bytes to the PTY's parent fd, e.g. keystrokes forwarded from a
/// client. Returns `false` if the fd is closed (child likely exited).
pub fn write_to_raw_fd(fd: BorrowedFd, data: &[u8]) -> bool {
    match write(fd, data) {
        Ok(_) => true,
        Err(Errno::AGAIN) => true, // transient backpressure, not fatal
        Err(_) => false,
    }
}

/// Update the PTY's terminal size, notifying the child process (SIGWINCH).
pub fn resize_pty(fd: BorrowedFd, cols: u16, rows: u16, cell_width: u16, cell_height: u16) -> bool {
    let winsize = termios::Winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: cols * cell_width,
        ws_ypixel: rows * cell_height,
    };

    termios::tcsetwinsize(fd, winsize).is_ok()
}
