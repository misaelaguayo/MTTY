use std::sync::Arc;

use font_kit::{
    family_name::FamilyName, handle::Handle, properties::Properties, source::SystemSource,
};

pub fn get_font(font_name: String) -> Result<Arc<Vec<u8>>, Box<dyn std::error::Error>> {
    let handle = SystemSource::new()
        .select_best_match(&[FamilyName::Title(font_name)], &Properties::new())?;

    match handle {
        Handle::Path { .. } => Err("Path font".into()),
        Handle::Memory { bytes, .. } => {
            Ok(bytes)
        }
    }
}
