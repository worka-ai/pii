use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Capabilities {
    pub token_offsets: bool,
    pub lemma: bool,
    pub pos: bool,
    pub ner: bool,
    pub sentences: bool,
}

impl Capabilities {
    pub fn basic() -> Self {
        Self {
            token_offsets: true,
            lemma: false,
            pos: false,
            ner: false,
            sentences: false,
        }
    }
}
