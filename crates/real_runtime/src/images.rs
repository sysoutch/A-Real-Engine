//! Which images of a project may be compressed on the graphics card.

use real_engine::prelude::*;

use crate::ProjectSettings;

/// Lets a game keep its images the way the project's settings say. Do it again
/// after they changed, and after images were added.
pub fn use_image_settings(world: &mut World, settings: &ProjectSettings) {
    let images = world.resource::<Assets<Image>>();
    let known = images.names().into_iter().filter_map(|name| {
        let exact = settings.exact_images.iter().any(|file| holds(file, name));
        Some((images.find(name)?, exact))
    });
    let known: Vec<_> = known.collect();
    let mut compression = world.get_resource_or_insert_with(ImageCompression::default);
    compression.on = settings.compress_images;
    for (image, exact) in known {
        compression.keep_exact(image, exact);
    }
}

/// Whether an image is this file, or a part of this model.
fn holds(file: &str, image: &str) -> bool {
    let rest = image.strip_prefix(file);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('#'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_and_whole_models_are_kept_exact_and_can_be_let_go() {
        let mut app = App::new();
        let names = ["a.png", "ab.png", "m.glb#skin", "m.glb#eyes", "m.glb2"];
        let mut images = app.world.resource_mut::<Assets<Image>>();
        let handles = names.map(|name| images.add_named(name, Image::empty(false)));
        let mut settings = ProjectSettings {
            exact_images: vec!["a.png".into(), "m.glb".into()],
            ..Default::default()
        };
        use_image_settings(&mut app.world, &settings);
        let exact = |app: &App| {
            let known = app.world.resource::<ImageCompression>();
            handles.map(|handle| known.is_exact(handle))
        };
        assert_eq!(exact(&app), [true, false, true, true, false]);
        settings.exact_images.clear();
        settings.compress_images = false;
        use_image_settings(&mut app.world, &settings);
        assert_eq!(exact(&app), [false; 5]);
        assert!(!app.world.resource::<ImageCompression>().on);
    }
}
