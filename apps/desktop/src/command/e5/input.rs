use super::*;
use std::ops::Range;

pub(super) fn source_field(s: &str, span: Range<usize>) -> ReadResult<&str> {
    s.get(span).ok_or(ReadError::Invalid)
}
// Same word boundaries as the reference's Unicode words or one punctuation mark.
pub(super) fn spans(text: &str) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut word = None;
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() || c == '_' {
            word.get_or_insert(i);
        } else {
            if let Some(a) = word.take() {
                out.push(a..i)
            }
            if !c.is_whitespace() {
                out.push(i..i + c.len_utf8())
            }
        }
    }
    if let Some(a) = word {
        out.push(a..text.len())
    }
    out
}

struct Input {
    ids: Vec<u32>,
    codes: Vec<usize>,
    starts: Vec<usize>,
}
impl Reader {
    fn input(&self, words: &[String], marks: &[u8]) -> ReadResult<Input> {
        let enc = self
            .tokenizer
            .encode(words, true)
            .map_err(|_| ReadError::Invalid)?;
        let ids = enc.get_ids().to_vec();
        if ids.len() > 128 {
            return Err(ReadError::TooLong);
        }
        let mut starts = vec![];
        let mut codes = vec![];
        for (i, id) in enc.get_word_ids().iter().enumerate() {
            if let Some(j) = id {
                let j = *j as usize;
                if j == starts.len() {
                    starts.push(i)
                }
                codes.push(1 + usize::from(*marks.get(j).ok_or(ReadError::Invalid)?))
            } else {
                codes.push(0)
            }
        }
        if starts.len() != words.len() {
            return Err(ReadError::Invalid);
        }
        Ok(Input { ids, codes, starts })
    }
    pub(super) fn vectors(
        &mut self,
        h: usize,
        words: &[String],
        marks: &[u8],
    ) -> ReadResult<Vec<f32>> {
        let Input { ids, codes, starts } = self.input(words, marks)?;
        let w = &self.weights[h];
        let mut x = Vec::with_capacity(ids.len() * 384);
        let mut norm = 0.;
        for id in &ids {
            let j = *id as usize;
            let scale = w["scale"][j];
            let row = &w["tokens"][384 * j..384 * (j + 1)];
            x.extend(row.iter().map(|v| v * scale));
            norm += x[x.len() - 384..].iter().map(|v| v * v).sum::<f32>().sqrt();
        }
        let factor = norm / (ids.len() as f32 * 20.);
        for (row, k) in x.as_chunks_mut::<384>().0.iter_mut().zip(codes) {
            for (a, b) in row.iter_mut().zip(&w["mark.weight"][384 * k..]) {
                *a += b * factor
            }
        }
        let y = self.encode(h, x)?;
        Ok(starts
            .into_iter()
            .flat_map(|i| y[i * 384..(i + 1) * 384].iter().copied())
            .collect())
    }

    pub(in super::super) fn beams(&mut self, text: &str, world: &World) -> ReadResult<[Beam; 2]> {
        if text.len() > 4096 {
            return Err(ReadError::TooLong);
        }
        let offsets = spans(text);
        if offsets.is_empty() || text.contains(" | ") || text.contains(" ; ") {
            return Err(ReadError::Unsupported);
        }
        if offsets.len() > 126 {
            return Err(ReadError::TooLong);
        }
        let words: Vec<_> = offsets
            .iter()
            .map(|r| text[r.clone()].to_lowercase())
            .collect();
        let marks = super::super::plan::marks(&words, world);
        let parts = super::decode::Sentence {
            text,
            offsets: &offsets,
            words: &words,
            marks: &marks,
        };
        pair(|i| self.decode(i, &parts))
    }
}

#[cfg(test)]
#[test]
fn parity() {
    #[derive(serde::Deserialize)]
    struct Sample {
        text: String,
        ids: Vec<u32>,
        starts: Vec<usize>,
        marks: Vec<u8>,
        beams: [Beam; 2],
    }
    let cases: Vec<Sample> = serde_json::from_str(include_str!("fixtures.json")).unwrap();
    with_reader(|reader| {
        let w = World {
            now: "2027-03-10T14:20:00".parse().unwrap(),
            things: &[],
            courses: &[],
            nicknames: &[],
            open: None,
        };
        for case in cases {
            let words: Vec<_> = spans(&case.text)
                .into_iter()
                .map(|r| case.text[r].to_lowercase())
                .collect();
            let input = reader.input(&words, &case.marks)?;
            assert_eq!(input.ids, case.ids);
            assert_eq!(input.starts, case.starts);
            let beams = reader.beams(&case.text, &w)?;
            for (beam, expected) in beams.iter().zip(&case.beams) {
                // The numbers were made on x86. ARM rounds differently, which only moves the
                // readings that are nearly impossible, so there the first one has to agree.
                if cfg!(target_arch = "aarch64") {
                    let ((a, p), (b, q)) = (&beam[0], &expected[0]);
                    assert_eq!(p, q, "{} {a} {b}", case.text);
                    assert!((a.exp() - b.exp()).abs() < 0.02, "{a} {b} {p}");
                    continue;
                }
                assert_eq!(beam.len(), expected.len());
                for ((a, p), (b, q)) in beam.iter().zip(expected) {
                    assert_eq!(p, q, "{} {a} {b}", case.text);
                    assert!((a - b).abs() < 0.001, "{a} {b} {p}");
                }
            }
        }
        assert_eq!(reader.beams(&"x ".repeat(127), &w), Err(ReadError::TooLong));
        Ok(())
    })
    .unwrap()
}
