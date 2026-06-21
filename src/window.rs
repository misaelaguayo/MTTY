use std::time::Duration;

use sdl2::{event::Event, keyboard::Keycode, pixels::Color, rwops::RWops, ttf::FontStyle};

use crate::font::get_font;

pub struct Window {
}

impl Window {
    pub fn run(&self) -> Result<(), Box<dyn std::error::Error>> {
        let sdl_context = sdl2::init()?;
        let video_subsystem = sdl_context.video()?;
        let ttf_context = sdl2::ttf::init().map_err(|e| e.to_string())?;

        let window = video_subsystem
            .window("MTTY", 800, 600)
            .position_centered()
            .opengl()
            .build()
            .map_err(|e| e.to_string())?;

        let mut canvas = window.into_canvas().build().map_err(|e| e.to_string())?;
        let texture_creator = canvas.texture_creator();

        let font_mem = get_font("Hack Nerd Font".into())?;
        let rwops = RWops::from_bytes(&font_mem).map_err(|e| e.to_string())?;
        let mut font = ttf_context.load_font_from_rwops(rwops, 240)?;
        font.set_style(FontStyle::BOLD);

        let surface = font
            .render("Hello")
            .blended(Color::RGBA(255, 0, 0, 255))
            .map_err(|e| e.to_string())?;
        let texture = texture_creator
            .create_texture_from_surface(&surface)
            .map_err(|e| e.to_string())?;


        canvas.clear();
        canvas.copy(&texture, None, None)?;

        canvas.present();
        let mut event_pump = sdl_context.event_pump()?;

        'running: loop {
            for event in event_pump.poll_iter() {
                match event {
                    Event::Quit { .. }
                    | Event::KeyDown {
                        keycode: Some(Keycode::Escape),
                        ..
                    } => break 'running,
                    _ => {}
                }
            }
        }

        // canvas.clear();
        // canvas.present();
        ::std::thread::sleep(Duration::new(0, 1_000_000_000u32 / 30));

        Ok(())
    }
}
