//! Photo import: turn uploaded image bytes into a colour analysis, a
//! category suggestion (k-NN over the user's own wardrobe) and a small
//! thumbnail for display.

use base64::Engine;
use vane_core::classify::Prediction;
use vane_core::{analyze_image, Category, ImageAnalysis, KnnClassifier, Wardrobe};

/// Everything derived from one uploaded photo.
#[derive(Debug, Clone, PartialEq)]
pub struct PhotoImport {
    pub analysis: ImageAnalysis,
    /// JPEG thumbnail as a `data:` URL, ready for an `<img src>`.
    pub thumbnail: String,
    /// Category suggested by the k-NN classifier, when the wardrobe has
    /// enough labelled photos to learn from.
    pub suggested: Option<Prediction<Category>>,
}

/// Analyse uploaded image bytes against the current wardrobe.
pub fn import_photo(bytes: &[u8], wardrobe: &Wardrobe) -> Result<PhotoImport, String> {
    let analysis = analyze_image(bytes).map_err(|e| e.to_string())?;
    let thumbnail = make_thumbnail(bytes)?;
    let suggested = suggest_category(&analysis, wardrobe);
    Ok(PhotoImport {
        analysis,
        thumbnail,
        suggested,
    })
}

fn make_thumbnail(bytes: &[u8]) -> Result<String, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let thumb = img.thumbnail(192, 192).to_rgb8();
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 75);
    thumb
        .write_with_encoder(encoder)
        .map_err(|e| e.to_string())?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&out);
    Ok(format!("data:image/jpeg;base64,{b64}"))
}

/// Train a k-NN on garments that have stored feature vectors and predict a
/// category for the new photo. Returns `None` below 3 training examples —
/// guessing from almost nothing would just be noise.
fn suggest_category(analysis: &ImageAnalysis, wardrobe: &Wardrobe) -> Option<Prediction<Category>> {
    let knn = KnnClassifier::fit(
        wardrobe
            .iter()
            .filter_map(|(_, g)| g.features.map(|f| (f, g.category))),
    );
    if knn.len() < 3 {
        return None;
    }
    knn.predict(&analysis.features, 3)
}
