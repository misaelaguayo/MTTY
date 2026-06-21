pub mod font;
pub mod pty;
pub mod window;

use pty::Pty;

struct Terminal {
    pty: Pty,
}

fn main() {
    let window = window::Window {};
    let font_path = font::get_font("Hack Nerd Font".into());

    // match font_path {
    //     Ok(path) => println!("{path}"),
    //     Err(e) => {println!("{e}")}
    // }

    window.run().unwrap();
}
