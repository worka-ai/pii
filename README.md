# Worka PII

Worka PII is a Rust library for detecting and anonymizing personally identifiable information (PII).
It provides deterministic, capability-aware NLP pipelines designed to run on CPU-only environments
with explicit auditability and controlled degradation when language features are unavailable.

This crate was extracted from the Worka internal monorepo to become a standalone, reusable
component. The APIs and the RFCs are maintained here to support independent development and
external adoption.

## Features

- Deterministic PII detection with stable byte offsets
- Regex, validator, dictionary, and NER-backed recognizers
- Capability-aware pipeline (tokenization, lemma, POS, NER)
- Configurable anonymization operators (redact, mask, replace, hash)
- Optional Candle-based NER via `candle-ner` feature

## Quick Start

```rust
use pii::anonymize::{AnonymizeConfig, Anonymizer};
use pii::nlp::SimpleNlpEngine;
use pii::presets::default_recognizers;
use pii::{Analyzer, PolicyConfig};
use pii::types::Language;

let analyzer = Analyzer::new(
    Box::new(SimpleNlpEngine::default()),
    default_recognizers(),
    Vec::new(),
    PolicyConfig::default(),
);

let text = "Contact me at jane@example.com.";
let result = analyzer.analyze(text, &Language::from("en")).unwrap();
let redacted = Anonymizer::anonymize(text, &result.entities, &AnonymizeConfig::default()).unwrap();

assert!(redacted.text.contains("<REDACTED>"));
```

## Specification

The full specification is in `docs/rfc-1200-pii.md` and defines the data model, pipeline behavior,
capability reporting, and conformance requirements.

## Tests

```bash
cargo test
```

Candle NER tests are ignored by default and require `--features candle-ner` plus a model:

```bash
PII_CANDLE_MODEL_DIR=/path/to/model \
  cargo test --features candle-ner --test candle_ner -- --ignored
```

You can also set `PII_CANDLE_MODEL_ID` to download a model via `hf-hub`.

## License

Licensed under either of:
- Apache License, Version 2.0
- MIT license
