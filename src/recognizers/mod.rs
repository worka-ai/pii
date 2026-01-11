use crate::types::{Detection, EntityType, NlpArtifacts};

pub trait Recognizer: Send + Sync {
    fn name(&self) -> &str;
    fn supported_entities(&self) -> &[EntityType];
    fn analyze(&self, text: &str, artifacts: &NlpArtifacts) -> Vec<Detection>;
}

pub mod dictionary;
pub mod ner;
pub mod regex;
pub mod validator;
