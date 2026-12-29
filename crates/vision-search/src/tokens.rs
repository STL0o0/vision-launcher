//! Cuts text into the pieces the model knows, as BERT's uncased tokenizer does.
use crate::words;
use std::collections::HashMap;

/// Longer words are not looked up.
const LONGEST: usize = 100;

pub(crate) struct Tokens {
    pieces: HashMap<String, u32>,
    unknown: u32,
    begin: u32,
    end: u32,
}

impl Tokens {
    /// From the model's `tokenizer.json`.
    pub fn read(json: &[u8]) -> Option<Self> {
        let json: serde_json::Value = serde_json::from_slice(json).ok()?;
        let vocab = json["model"]["vocab"].as_object()?;
        let pieces: HashMap<String, u32> = vocab
            .iter()
            .filter_map(|(piece, id)| Some((piece.clone(), u32::try_from(id.as_u64()?).ok()?)))
            .collect();
        let id = |piece: &str| pieces.get(piece).copied();
        Some(Self {
            unknown: id("[UNK]")?,
            begin: id("[CLS]")?,
            end: id("[SEP]")?,
            pieces,
        })
    }

    /// At most `most` pieces, the ones that begin and end every text among them.
    pub fn cut(&self, text: &str, most: usize) -> Vec<u32> {
        let mut out = vec![self.begin];
        let mut word = String::new();
        for c in text.chars() {
            let alone = !c.is_alphanumeric() && !c.is_whitespace() || is_chinese(c);
            if alone || c.is_whitespace() {
                self.word(&word, &mut out);
                word.clear();
            }
            if alone && !c.is_control() {
                self.word(c.encode_utf8(&mut [0; 4]), &mut out);
            } else if !alone && !c.is_whitespace() {
                words::plain(c, &mut word);
            }
        }
        self.word(&word, &mut out);
        out.truncate(most.saturating_sub(1));
        out.push(self.end);
        out
    }

    /// The longest pieces a word is made of, or the one for unknown words.
    fn word(&self, word: &str, out: &mut Vec<u32>) {
        if word.is_empty() {
            return;
        }
        let from = out.len();
        let mut start = 0;
        while start < word.len() && word.chars().count() <= LONGEST {
            let ends = word[start..].char_indices().rev();
            let found = ends.map(|(i, c)| start + i + c.len_utf8()).find_map(|end| {
                let piece = &word[start..end];
                let id = if start == 0 {
                    self.pieces.get(piece)
                } else {
                    self.pieces.get(&format!("##{piece}"))
                };
                Some((end, *id?))
            });
            let Some((end, id)) = found else { break };
            out.push(id);
            start = end;
        }
        if start < word.len() {
            out.truncate(from);
            out.push(self.unknown);
        }
    }
}

fn is_chinese(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{2FA1F}')
}
