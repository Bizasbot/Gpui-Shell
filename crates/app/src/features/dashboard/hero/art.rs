//! The sprites as pictures GPUI can paint: each PNG/JPEG is decoded once, on
//! first use, and kept for the life of the app (about 14 MB of pixels for
//! the whole set; a hidden panel decodes nothing).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use gpui_kit::*;

/// One layer of the scene: encoded bytes and where it sits, in scene units
/// (the reference's 600 × 300 viewBox).
pub struct Sprite {
    pub bytes: &'static [u8],
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

static DECODED: LazyLock<Mutex<HashMap<usize, Arc<RenderImage>>>> = LazyLock::new(Default::default);

/// The sprite's picture, decoded on first ask. `None` when its bytes are
/// damaged, in which case the layer is simply not drawn.
pub fn picture(sprite: &'static Sprite) -> Option<Arc<RenderImage>> {
    let key = sprite.bytes.as_ptr() as usize;
    let mut decoded = DECODED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(image) = decoded.get(&key) {
        return Some(image.clone());
    }
    let image = decode(sprite.bytes)?;
    decoded.insert(key, image.clone());
    Some(image)
}

/// Decodes PNG or JPEG bytes into what GPUI paints (it wants BGRA).
fn decode(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut rgba = image::load_from_memory(bytes).ok()?.into_rgba8();
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Sprite, picture};
    use crate::features::dashboard::hero::sprites;

    #[test]
    fn every_shipped_sprite_decodes_at_the_size_its_manifest_says() {
        let mut all: Vec<&'static Sprite> = [
            &sprites::BEAM,
            &sprites::MON_BASE,
            &sprites::MON_GLASS,
            &sprites::MON_ROSE,
            &sprites::MON_SCAN,
            &sprites::TORSO,
            &sprites::HEAD_BASE,
            &sprites::EYES_UNDER,
            &sprites::IRISES,
            &sprites::EYES_OVER,
            &sprites::LID,
            &sprites::BROWS,
            &sprites::GLASSES,
            &sprites::LENSWEEP,
            &sprites::MUS_BODY,
            &sprites::SWEAT,
            &sprites::ROSE_STEM,
            &sprites::ROSE_BLOOM,
            &sprites::ROSE_GLOW,
            &sprites::ROSE_UNFURL,
            &sprites::ROSE_RING,
            &sprites::ROSE_SHIMMER,
            &sprites::ROSE_PETAL,
            &sprites::ROSE_STEMLIGHT,
            &sprites::EG_HALO,
            &sprites::EG_BODY,
            &sprites::EG_HEAD,
            &sprites::EG_LID,
            &sprites::EG_FRAG,
            &sprites::EG_LABEL,
            &sprites::ARMS,
            &sprites::KBD,
            &sprites::KEYGLOW,
            &sprites::HAND_L,
            &sprites::HAND_R,
            &sprites::HANDBLUR,
        ]
        .into();
        all.extend(sprites::MUS_R.iter().chain(&sprites::MUS_L));
        all.extend(sprites::EG_EARL.iter().chain(&sprites::EG_EARR));
        all.extend(sprites::EG_TRUNK.iter());
        all.extend(sprites::SPARK.iter());
        for sprite in all {
            let image = picture(sprite).expect("decodes");
            let size = image.size(0);
            // The art is rendered at 2x: twice the scene units, give or take
            // the pixel a crop rounds up.
            let (w, h) = (size.width.0 as f32 / 2., size.height.0 as f32 / 2.);
            assert!(
                (w - sprite.w).abs() <= 1.5 && (h - sprite.h).abs() <= 1.5,
                "{w}x{h} vs {}x{}",
                sprite.w,
                sprite.h
            );
        }
    }

    #[test]
    fn a_picture_is_decoded_once() {
        let a = picture(&sprites::TORSO).unwrap();
        let b = picture(&sprites::TORSO).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
    }

    #[test]
    fn damaged_bytes_draw_nothing() {
        static BAD: Sprite = Sprite {
            bytes: b"nope",
            x: 0.,
            y: 0.,
            w: 1.,
            h: 1.,
        };
        assert!(picture(&BAD).is_none());
    }
}
