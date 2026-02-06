#![cfg(feature = "candle-ner")]

use candle::{Device, Tensor};
use candle_nn::VarBuilder;
use candle_nn::ops::softmax;
use candle_transformers::models::debertav2::{
    Config as DebertaV2Config, DebertaV2NERModel, Id2Label,
};
use hf_hub::{Repo, RepoType, api::sync::Api};
use pii::error::{PiiError, PiiResult};
use pii::nlp::candle::{CandleNerEngine, CandleNerModel};
use pii::nlp::{NlpEngine, SimpleNlpEngine};
use pii::types::{EntityType, Language, NerSpan};
use std::path::PathBuf;
use tokenizers::{PaddingParams, Tokenizer};

struct DebertaNerModel {
    name: String,
    model: DebertaV2NERModel,
    tokenizer: Tokenizer,
    id2label: Id2Label,
}

impl DebertaNerModel {
    fn load(source: ModelSource) -> PiiResult<Self> {
        let (name, config_path, tokenizer_path, weights_path) = source.resolve_files()?;
        let config = std::fs::read_to_string(&config_path)
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        let config: DebertaV2Config =
            serde_json::from_str(&config).map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        let id2label = config
            .id2label
            .clone()
            .ok_or_else(|| PiiError::NlpEngine("missing id2label in model config".to_string()))?;
        let mut tokenizer = Tokenizer::from_file(&tokenizer_path)
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        tokenizer.with_padding(Some(PaddingParams::default()));
        let device = Device::Cpu;
        let vb = unsafe {
            VarBuilder::from_mmaped_safetensors(
                &[weights_path],
                candle_transformers::models::debertav2::DTYPE,
                &device,
            )
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?
        };
        let vb = vb.set_prefix("deberta");
        let model = DebertaV2NERModel::load(vb, &config, Some(id2label.clone()))
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        Ok(Self {
            name,
            model,
            tokenizer,
            id2label,
        })
    }
}

impl CandleNerModel for DebertaNerModel {
    fn model_name(&self) -> &str {
        &self.name
    }

    fn infer(&self, device: &Device, text: &str, _language: &Language) -> PiiResult<Vec<NerSpan>> {
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        let input_ids = Tensor::stack(
            &[Tensor::new(encoding.get_ids(), device)
                .map_err(|err| PiiError::NlpEngine(err.to_string()))?],
            0,
        )
        .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        let attention_mask = Tensor::stack(
            &[Tensor::new(encoding.get_attention_mask(), device)
                .map_err(|err| PiiError::NlpEngine(err.to_string()))?],
            0,
        )
        .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        let token_type_ids = Tensor::stack(
            &[Tensor::new(encoding.get_type_ids(), device)
                .map_err(|err| PiiError::NlpEngine(err.to_string()))?],
            0,
        )
        .map_err(|err| PiiError::NlpEngine(err.to_string()))?;

        let logits = self
            .model
            .forward(&input_ids, Some(token_type_ids), Some(attention_mask))
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        let max_scores_vec = softmax(&logits, 2)
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?
            .max(2)
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?
            .to_vec2::<f32>()
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
        let max_indices_vec: Vec<Vec<u32>> = logits
            .argmax(2)
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?
            .to_vec2()
            .map_err(|err| PiiError::NlpEngine(err.to_string()))?;

        let special_mask = encoding.get_special_tokens_mask();
        let offsets = encoding.get_offsets();
        let scores = &max_scores_vec[0];
        let indices = &max_indices_vec[0];

        let mut spans: Vec<NerSpan> = Vec::new();
        let mut current: Option<NerSpan> = None;
        for (idx, label_idx) in indices.iter().enumerate() {
            if special_mask[idx] == 1 {
                continue;
            }
            let label = match self.id2label.get(label_idx) {
                Some(label) => label.as_str(),
                None => continue,
            };
            if label == "O" {
                if let Some(span) = current.take() {
                    spans.push(span);
                }
                continue;
            }
            let (tag, entity_label) = split_label(label);
            let entity_type = match entity_label.and_then(label_to_entity) {
                Some(entity_type) => entity_type,
                None => continue,
            };
            let (start, end) = offsets[idx];
            let score = scores[idx];

            let start_new = tag == Some("B");
            match current.as_mut() {
                Some(span)
                    if !start_new && span.entity_type == entity_type && start <= span.end =>
                {
                    span.end = end.max(span.end);
                    if score > span.score {
                        span.score = score;
                    }
                }
                _ => {
                    if let Some(span) = current.take() {
                        spans.push(span);
                    }
                    current = Some(NerSpan {
                        entity_type,
                        start,
                        end,
                        score,
                        model: self.name.clone(),
                    });
                }
            }
        }
        if let Some(span) = current.take() {
            spans.push(span);
        }

        Ok(spans)
    }
}

#[test]
#[ignore]
fn test_candle_deberta_ner() -> PiiResult<()> {
    let source = match ModelSource::from_env() {
        Some(source) => source,
        None => return Ok(()),
    };
    let model = DebertaNerModel::load(source)?;
    let engine = CandleNerEngine::new(Box::new(SimpleNlpEngine::default()), Box::new(model))?;
    let text = "John Doe works at Acme Corp in Paris.";
    let artifacts = engine.analyze(text, &Language::from("en"))?;
    let mut kinds = std::collections::HashSet::new();
    for span in &artifacts.ner {
        kinds.insert(span.entity_type.clone());
    }
    assert!(artifacts.capabilities.ner);
    assert!(kinds.contains(&EntityType::Person));
    Ok(())
}

fn split_label(label: &str) -> (Option<&str>, Option<&str>) {
    if let Some(rest) = label.strip_prefix("B-") {
        return (Some("B"), Some(rest));
    }
    if let Some(rest) = label.strip_prefix("I-") {
        return (Some("I"), Some(rest));
    }
    (None, Some(label))
}

fn label_to_entity(label: &str) -> Option<EntityType> {
    match label {
        "PER" => Some(EntityType::Person),
        "ORG" => Some(EntityType::Organization),
        "LOC" => Some(EntityType::Location),
        _ => None,
    }
}

enum ModelSource {
    Local(PathBuf),
    Hub(String),
}

impl ModelSource {
    fn from_env() -> Option<Self> {
        if let Ok(path) = std::env::var("PII_CANDLE_MODEL_DIR") {
            return Some(ModelSource::Local(PathBuf::from(path)));
        }
        if let Ok(model_id) = std::env::var("PII_CANDLE_MODEL_ID") {
            return Some(ModelSource::Hub(model_id));
        }
        None
    }

    fn resolve_files(&self) -> PiiResult<(String, PathBuf, PathBuf, PathBuf)> {
        let revision =
            std::env::var("PII_CANDLE_MODEL_REVISION").unwrap_or_else(|_| "main".to_string());
        match self {
            ModelSource::Local(path) => {
                let config = path.join("config.json");
                let tokenizer = path.join("tokenizer.json");
                let weights = path.join("model.safetensors");
                Ok((
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("local-deberta-ner")
                        .to_string(),
                    config,
                    tokenizer,
                    weights,
                ))
            }
            ModelSource::Hub(model_id) => {
                let repo = Repo::with_revision(model_id.clone(), RepoType::Model, revision);
                let api = Api::new().map_err(|err| PiiError::NlpEngine(err.to_string()))?;
                let api = api.repo(repo);
                let config = api
                    .get("config.json")
                    .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
                let tokenizer = api
                    .get("tokenizer.json")
                    .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
                let weights = api
                    .get("model.safetensors")
                    .map_err(|err| PiiError::NlpEngine(err.to_string()))?;
                Ok((model_id.clone(), config, tokenizer, weights))
            }
        }
    }
}
