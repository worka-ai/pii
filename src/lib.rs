//! PII detection and anonymization interfaces.
//!
//! Specification: `docs/rfc-1200-pii.md`.

pub mod analyzer;
pub mod anonymize;
pub mod capabilities;
pub mod config;
pub mod context;
pub mod decision;
pub mod error;
pub mod nlp;
pub mod presets;
pub mod profile;
pub mod recognizers;
pub mod types;

pub use analyzer::Analyzer;
pub use anonymize::{AnonymizeConfig, Anonymizer, Operator};
pub use capabilities::Capabilities;
pub use config::PolicyConfig;
pub use error::{PiiError, PiiResult};
pub use presets::default_recognizers;
pub use profile::{ContextTerms, LanguageProfile, LanguageRegistry};
pub use types::{
    AnalyzeResult, AnonymizeResult, AnonymizedItem, Detection, DetectionExplanation, EntityType,
    Language, NerSpan, NlpArtifacts, Token, LANGUAGE_DE, LANGUAGE_EN, LANGUAGE_ES,
};

pub const SPEC_PATH: &str = "docs/rfc-1200-pii.md";
