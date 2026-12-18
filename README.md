# MTTY

A simple GPU-accelerated terminal emulator written in Rust.

![MTTY running zsh](https://github.com/user-attachments/assets/dc1edc01-d569-4b1b-b56e-889eea88f54c)
![MTTY running nushell](https://github.com/user-attachments/assets/f16bba0f-9a37-45f4-be57-8684d4b201fe)

## How it works

MTTY creates a [pseudoterminal](https://en.wikipedia.org/wiki/Pseudoterminal) (PTY)
using safe Rust wrappers around the underlying C syscalls (`openpty`, `fork`, `setsid`, `execvp`, …).

- The **shell** (zsh, nushell, bash, …) runs as a child process attached to the PTY's slave side.
- **MTTY** holds the master side: it writes your keystrokes to it and reads the shell's output back.
- Output is parsed for ANSI escape sequences using Alacritty's [`vte`](https://crates.io/crates/vte) parser
  and rendered on the GPU with WGPU
- Replacing the vte crate with libghostty would most likely be much better

## Status

## Building

    cargo run --release
