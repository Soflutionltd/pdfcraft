//! Reading text lines in the Latin alphabet with accents: a line recogniser for the PP-OCRv5
//! Latin model (PaddleOCR, Apache-2.0), run by rten like the ocrs models. It reads French,
//! Spanish, German, Italian, Portuguese and the other Latin-script languages the ocrs
//! recognition model cannot (it has no accented letters). It only reads lines: finding them on
//! the page stays with the ocrs detector, so the reading order and the line padding are the
//! same whichever model reads.
//!
//! The model is optional. When [`LATIN_RECOGNITION_MODEL`] sits beside the ocrs models,
//! [`crate::Ocr`] reads each upright line with it; without it, nothing changes.

use std::path::Path;

use rten_tensor::NdTensor;
use rten_tensor::prelude::*;

use super::{OcrError, Word};

/// The model file, as named in ATTRIBUTION.toml.
pub const LATIN_RECOGNITION_MODEL: &str = "latin-text-recognition.onnx";
/// Its SHA-256, as in ATTRIBUTION.toml.
pub const LATIN_RECOGNITION_MODEL_SHA256: &str = "b20bd37c168a570f583afbc8cd7925603890efbcdc000a59e22c269d160b5f5a";

/// The model's characters, one per line, in the order of its output classes after the CTC
/// blank (class 0). The class after the last one is the space. Taken from the model file's own
/// `character` metadata (see ATTRIBUTION.toml).
const DICTIONARY: &str = include_str!("latin_dict.txt");

/// The height, in pixels, a line image is scaled to: the model's fixed input height.
const LINE_HEIGHT: usize = 48;
/// The narrowest input the model reads well: a short line is padded to it, as PaddleOCR does.
const MIN_INPUT_WIDTH: usize = 320;
/// The widest input read in one pass; a longer line is scaled down to it rather than refused.
const MAX_INPUT_WIDTH: usize = 4800;

/// A loaded Latin line recogniser. Loading takes a moment; keep one and reuse it.
pub struct LatinReader {
    model: rten::Model,
    /// The characters of classes 1..=len; class len + 1 is the space.
    characters: Vec<String>,
}

/// One character the model read, with the time step it came from and how sure it was.
#[derive(Clone, Debug, PartialEq)]
struct Read {
    text: String,
    step: usize,
    probability: f32,
}

impl LatinReader {
    /// Load the model from `path`.
    pub fn load(path: &Path) -> Result<LatinReader, OcrError> {
        let model = rten::Model::load_file(path).map_err(|e| OcrError::Load(path.display().to_string(), e.to_string()))?;
        let characters: Vec<String> = DICTIONARY.lines().map(str::to_string).collect();
        Ok(LatinReader { model, characters })
    }

    /// Read the line inside `rect` ([left, top, right, bottom], pixels) of `pixels`, a
    /// `width` × `height` image with `channels` (1 or 3) bytes per pixel. The words come back
    /// in reading order with boxes in image pixels, each with the model's confidence.
    pub(crate) fn read_line(&self, pixels: &[u8], width: u32, height: u32, channels: usize, rect: [f32; 4]) -> Result<Vec<Word>, OcrError> {
        let Some(crop) = Crop::new(width, height, rect) else { return Ok(Vec::new()) };
        let input_width = crop.scaled_width();
        let padded = input_width.max(MIN_INPUT_WIDTH);
        // Normalised to [-1, 1] in blue, green, red order, as the model was trained; the
        // padding is 0, PaddleOCR's own padding value.
        let mut input = NdTensor::<f32, 4>::zeros([1, 3, LINE_HEIGHT, padded]);
        for y in 0..LINE_HEIGHT {
            for x in 0..input_width {
                let rgb = crop.sample(pixels, width as usize, channels, x, y, input_width);
                for (plane, value) in [rgb[2], rgb[1], rgb[0]].into_iter().enumerate() {
                    input[[0, plane, y, x]] = value / 127.5 - 1.0;
                }
            }
        }
        let output = self.model.run_one(input.view().into(), None).map_err(|e| OcrError::Recognize(e.to_string()))?;
        let probabilities: NdTensor<f32, 3> = output.try_into().map_err(|_| OcrError::Recognize("the Latin model gave no class scores".into()))?;
        let [_, steps, classes] = probabilities.shape();
        if classes != self.characters.len() + 2 {
            return Err(OcrError::Recognize(format!("the Latin model reads {classes} classes, its dictionary names {}", self.characters.len() + 2)));
        }
        let best = (0..steps)
            .map(|step| (0..classes).map(|class| (class, probabilities[[0, step, class]])).fold((0, f32::MIN), |a, b| if b.1 > a.1 { b } else { a }));
        let read = decode(best, &self.characters);
        // Each time step covers the same width of the padded input; map it back to the page.
        let step_width = padded as f32 / steps.max(1) as f32;
        let to_page = crop.width_f32() / input_width as f32;
        Ok(words(&read, |step| crop.left_f32() + step as f32 * step_width * to_page, crop.top_bottom()))
    }
}

/// Collapse a CTC reading: repeated classes are one character, the blank (class 0) separates
/// them and is dropped, class `characters.len() + 1` is a space.
fn decode(best: impl Iterator<Item = (usize, f32)>, characters: &[String]) -> Vec<Read> {
    let mut out = Vec::new();
    let mut previous = 0;
    for (step, (class, probability)) in best.enumerate() {
        if class != 0 && class != previous {
            let text = characters.get(class - 1).cloned().unwrap_or_else(|| " ".to_string());
            out.push(Read { text, step, probability });
        }
        previous = class;
    }
    out
}

/// Split a reading into words at its spaces. A word's box runs from its first character's time
/// step to the step after its last (`x_of` maps a step to page x); its confidence is the mean of
/// its characters' probabilities, 0–100.
fn words(read: &[Read], x_of: impl Fn(usize) -> f32, (top, bottom): (f32, f32)) -> Vec<Word> {
    read.split(|r| r.text.trim().is_empty())
        .filter(|word| !word.is_empty())
        .filter_map(|word| {
            let (first, last) = (word.first()?, word.last()?);
            let text: String = word.iter().map(|r| r.text.as_str()).collect();
            let confidence = word.iter().map(|r| r.probability).sum::<f32>() / word.len() as f32 * 100.0;
            Some(Word::new(text, [x_of(first.step), top, x_of(last.step + 1), bottom], "ocrs").with_confidence(confidence))
        })
        .collect()
}

/// The part of the page a line is read from, clamped to the image.
struct Crop {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Crop {
    fn new(image_width: u32, image_height: u32, [left, top, right, bottom]: [f32; 4]) -> Option<Crop> {
        let clamp = |v: f32, max: u32| v.max(0.0).min(max as f32);
        let (l, t) = (clamp(left.floor(), image_width) as usize, clamp(top.floor(), image_height) as usize);
        let (r, b) = (clamp(right.ceil(), image_width) as usize, clamp(bottom.ceil(), image_height) as usize);
        (r > l + 1 && b > t + 1).then(|| Crop { left: l, top: t, width: r - l, height: b - t })
    }

    /// The line's width once scaled to [`LINE_HEIGHT`], within the model's limits.
    fn scaled_width(&self) -> usize {
        let width = (self.width as f32 * LINE_HEIGHT as f32 / self.height as f32).round() as usize;
        width.clamp(1, MAX_INPUT_WIDTH)
    }

    fn left_f32(&self) -> f32 {
        self.left as f32
    }

    fn width_f32(&self) -> f32 {
        self.width as f32
    }

    fn top_bottom(&self) -> (f32, f32) {
        (self.top as f32, (self.top + self.height) as f32)
    }

    /// The colour at (`x`, `y`) of the line scaled to `scaled_width` × [`LINE_HEIGHT`], read
    /// bilinearly from the page.
    fn sample(&self, pixels: &[u8], image_width: usize, channels: usize, x: usize, y: usize, scaled_width: usize) -> [f32; 3] {
        let fx = ((x as f32 + 0.5) * self.width as f32 / scaled_width as f32 - 0.5).clamp(0.0, (self.width - 1) as f32);
        let fy = ((y as f32 + 0.5) * self.height as f32 / LINE_HEIGHT as f32 - 0.5).clamp(0.0, (self.height - 1) as f32);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
        let at = |cx: usize, cy: usize| -> [f32; 3] {
            let i = ((self.top + cy) * image_width + self.left + cx) * channels;
            match (channels, pixels.get(i..i + channels)) {
                (3, Some(p)) => [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])],
                (_, Some(p)) => [f32::from(p[0]); 3],
                (_, None) => [255.0; 3],
            }
        };
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * ax;
            let bottom = c[k] + (d[k] - c[k]) * ax;
            top + (bottom - top) * ay
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn characters() -> Vec<String> {
        DICTIONARY.lines().map(str::to_string).collect()
    }

    fn class_of(c: &str) -> usize {
        characters().iter().position(|x| x == c).map(|i| i + 1).unwrap()
    }

    /// The dictionary carries the accented letters French needs: the reason this model exists.
    #[test]
    fn the_dictionary_has_the_accented_latin_letters() {
        let chars = characters();
        for c in ["é", "è", "ê", "à", "ç", "ù", "ô", "î", "œ", "ü", "ñ", "ß", "€"] {
            assert!(chars.iter().any(|x| x == c), "{c} missing");
        }
        assert!(chars.iter().all(|x| x.chars().count() == 1), "one character per class");
    }

    /// CTC: a repeated class is one letter, a blank between two equal classes makes two, and the
    /// class after the dictionary is a space that splits words.
    #[test]
    fn decoding_collapses_repeats_and_splits_words_at_spaces() {
        let chars = characters();
        let space = chars.len() + 1;
        let (e, t) = (class_of("é"), class_of("t"));
        // "été" with a doubled t time step, then a space, then "t" "t" kept apart by a blank.
        let steps = [e, e, 0, t, t, e, 0, space, t, 0, t];
        let read = decode(steps.iter().map(|&c| (c, 0.9)), &chars);
        let text: String = read.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(text, "été tt");
        let found = words(&read, |step| step as f32 * 10.0, (0.0, 20.0));
        assert_eq!(found.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["été", "tt"]);
        assert!(found[0].rect[2] <= found[1].rect[0], "the second word starts after the first ends: {found:?}");
        assert!(found.iter().all(|w| w.confidence.is_some_and(|c| c > 0.0 && c <= 100.0)));
    }

    /// A line box partly or wholly off the image is clamped to it, or read as nothing.
    #[test]
    fn a_line_outside_the_image_is_clamped_or_empty() {
        let inside = Crop::new(100, 50, [-10.0, -5.0, 40.0, 30.0]).unwrap();
        assert_eq!((inside.left, inside.top, inside.width, inside.height), (0, 0, 40, 30));
        assert!(Crop::new(100, 50, [120.0, 0.0, 140.0, 10.0]).is_none());
        assert!(Crop::new(100, 50, [10.0, 10.0, 10.5, 30.0]).is_none());
    }
}
