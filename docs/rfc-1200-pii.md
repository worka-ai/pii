# RFC 1200: PII Detection and Anonymization

Status: Draft
Date: 2025-01-08

## Abstract
This RFC specifies a PII detection and anonymization system designed for CPU-only execution, high throughput, and explicit auditability. The specification defines a capability-aware NLP pipeline, a controlled degradation model for partial language support, and a stable recognition/anonymization API suitable for embedded, server, and edge use cases. The design prioritizes deterministic behavior, clear explainability, and extensibility to new languages and recognition methods.

## Context and System Fit
The PII system is a foundational security and compliance capability used to identify and transform sensitive text before storage, transmission, and model interaction. The system must run reliably across constrained environments and support gradual expansion in language coverage without breaking existing behavior. The design described here is compatible with leading industry alternatives, while avoiding reliance on a single external runtime.

## Motivation
PII processing must be: (1) explicit, (2) testable, (3) performant without accelerators, and (4) adaptable to additional languages. A capability-aware pipeline avoids hard failures when a language lacks certain features (e.g., lemma or NER) and instead defines predictable, controlled degradation. This RFC provides the contract that enables independent teams to implement recognizers, NLP engines, and anonymizers without hidden assumptions.

## Scope
In scope:
- NLP artifact contract (tokens, offsets, lemma, POS, NER spans).
- Capability-aware pipeline and controlled degradation rules.
- Recognition framework, scoring, and overlap resolution.
- Anonymization operators and output semantics.
- Public API and interoperability requirements.
- Performance requirements for CPU-only deployment.

Out of scope:
- GPU-specific inference optimizations.
- Model distribution and licensing policy.
- UI-specific rendering of results.

## Normative Language
The key words MUST, MUST NOT, REQUIRED, SHOULD, SHOULD NOT, and MAY in this document are to be interpreted as described in RFC 2119.

## Terminology
- **Artifact**: An NLP-derived data structure containing tokens, offsets, and optional annotations.
- **Candidate**: A potential PII detection emitted by a recognizer.
- **Detection**: A final PII span returned by the decision engine.
- **Language Profile**: A per-language configuration describing capabilities and resources.
- **Recognizer**: A module that emits candidates (regex, dictionary, validator, or NER-based).
- **Context Enhancer**: A module that modifies candidate scores based on contextual terms.
- **Decision Engine**: The module responsible for thresholding, overlap resolution, and final selection.
- **Controlled Degradation**: Defined behavior when optional capabilities are unavailable.

## Design Goals
1. CPU-only performance with predictable latency.
2. Stable offsets and reproducible output ordering.
3. Capability-aware processing across languages.
4. Explainable scoring and deterministic conflict resolution.
5. Extensibility for new languages and recognizers.
6. No hidden state; every decision is auditable.

## Architecture Overview

```
+------------------+       +--------------------+       +-------------------+
|  Language Profile| ----> |   NLP Engine(s)    | ----> |   NlpArtifacts    |
+------------------+       +--------------------+       +-------------------+
           |                          |                           |
           v                          v                           v
+------------------+       +--------------------+       +-------------------+
|  Recognizers     | ----> | Context Enhancers  | ----> |  Decision Engine  |
+------------------+       +--------------------+       +-------------------+
                                                               |
                                                               v
                                                    +-------------------+
                                                    |   Detections      |
                                                    +-------------------+
                                                               |
                                                               v
                                                    +-------------------+
                                                    |   Anonymizer      |
                                                    +-------------------+
```

The pipeline MUST be modular. Recognizers and context enhancers MUST operate exclusively on the input text and `NlpArtifacts` to ensure consistent behavior across environments.

## Data Model

### Entity Types
Entity types MUST be represented as stable identifiers. The system MUST support both built-in and custom entity types.

```rust
pub enum EntityType {
  Email,
  Phone,
  IpAddress,
  Ipv6,
  CreditCard,
  Iban,
  Ssn,
  Itin,
  TaxId,
  Passport,
  DriverLicense,
  BankAccount,
  RoutingNumber,
  CryptoAddress,
  MacAddress,
  Uuid,
  Vin,
  Imei,
  Url,
  Domain,
  Hostname,
  Person,
  Location,
  Organization,
  Custom(String),
}
```

Implementations MUST support the built-in entity types above. Implementations MAY add
additional custom types, but MUST NOT alter the semantics of the built-ins. Some
types are primarily regex- or validator-based (e.g., SSN, ITIN, IBAN, routing numbers),
while others are typically NER-driven (Person, Organization, Location).

### Token and Artifact Structures
Tokens MUST include stable offsets and MAY include lemma and POS tags. Offsets MUST follow the rules in the Offset Model section.

```rust
pub struct Token {
  pub text: String,
  pub start: usize,
  pub end: usize,
  pub lemma: Option<String>,
  pub pos: Option<String>,
}

pub struct NlpArtifacts {
  pub language: Language,
  pub text_len: usize,
  pub tokens: Vec<Token>,
  pub sentences: Vec<(usize, usize)>,
  pub ner: Vec<NerSpan>,
  pub capabilities: Capabilities,
}

pub struct NerSpan {
  pub entity_type: EntityType,
  pub start: usize,
  pub end: usize,
  pub score: f32,
  pub model: String,
}
```

### Detections and Explanations
All detections MUST include a source recognizer and an explanation with sufficient detail for auditing.

```rust
pub struct Detection {
  pub entity_type: EntityType,
  pub start: usize,
  pub end: usize,
  pub score: f32,
  pub recognizer: String,
  pub explanation: DetectionExplanation,
}

pub enum DetectionExplanation {
  Regex { pattern_name: String },
  Validator { validator: String, passed: bool },
  Dictionary { source: String },
  Ner { model: String, raw_score: f32 },
  ContextBoost { base: f32, boost: f32, matched_terms: Vec<String> },
}
```

## Offset Model
Offsets MUST be byte offsets into the original UTF-8 text. The system MUST NOT emit offsets that split a codepoint. All transforms and anonymization steps MUST preserve mapping between original and output spans.

Implementations MAY provide helper utilities to convert byte offsets to character offsets, but the canonical representation MUST remain byte-based.

## Language Profiles and Capabilities

### Language Profiles
A language profile defines available capabilities and resources. Each language profile MUST specify:
- Tokenization method.
- Lemma/POS availability.
- NER model availability.
- Context keyword lists for recognizers.

Example:

```toml
[language.en]
capabilities = ["token_offsets", "lemma", "pos", "ner", "sentences"]
context.person = ["mr", "mrs", "dr", "patient", "name"]

[language.es]
capabilities = ["token_offsets", "lemma", "pos", "ner", "sentences"]
context.person = ["sr", "sra", "dr", "paciente", "nombre"]
```

### Capability Model
Capabilities MUST be declared explicitly and consumed by recognizers and enhancers.

```rust
pub struct Capabilities {
  pub token_offsets: bool,
  pub lemma: bool,
  pub pos: bool,
  pub ner: bool,
  pub sentences: bool,
}
```

### Controlled Degradation Rules
The pipeline MUST implement the following degradation behavior:

1. If `lemma` is unavailable, context enhancers MUST fall back to case-folded token text.
2. If `ner` is unavailable, NER-based recognizers MUST be disabled, not errored.
3. If `sentences` are unavailable, sentence-scoped context MUST fall back to fixed token windows.
4. If `pos` is unavailable, POS-gated recognizers MUST revert to token-text heuristics.

The system MUST surface capability limitations in the output metadata for transparency.

## Pipeline Stages

### 1. Normalization
The system MAY apply language-specific normalization (case-folding, unicode normalization) but MUST preserve original offsets. If normalization modifies content length, it MUST be performed on a separate representation to avoid offset drift.

### 2. Tokenization
Tokenization MUST produce stable token boundaries and offsets. Tokens MUST be ordered by start offset and MUST NOT overlap.

### 3. Sentence Segmentation
Sentence boundaries MUST be optional. If present, boundaries MUST be non-overlapping and in ascending order.

### 4. Lemmatization and POS
Lemma and POS tags MAY be produced. If produced, they MUST align to token boundaries and share the token offsets.

### 5. NER
NER outputs MUST be returned as `NerSpan` items with offsets aligned to the original text. Implementations MUST reconcile subword tokenization back to character spans deterministically.

### 6. Artifact Assembly
All artifacts MUST be packaged into `NlpArtifacts`. The system MUST record `Capabilities` in the artifact.

## Recognizer Framework

### Recognizer Contract
Recognizers MUST consume only `(text, artifacts)` and MUST return candidates. Recognizers MUST be deterministic for identical inputs.

```rust
pub trait Recognizer {
  fn name(&self) -> &str;
  fn supported_entities(&self) -> &[EntityType];
  fn analyze(&self, text: &str, artifacts: &NlpArtifacts) -> Vec<Detection>;
}
```

### Recognizer Classes

1. **Regex Recognizers**
   - MUST use precompiled regex.
   - SHOULD include named pattern identifiers for explanations.

2. **Validator Recognizers**
   - MUST validate structure beyond regex (e.g., Luhn, IBAN).
   - MUST lower score or discard if validation fails.

3. **Dictionary Recognizers**
   - MUST use deterministic dictionaries or FST structures.
   - SHOULD support per-language vocabularies.

4. **NER Recognizers**
   - MUST consume `artifacts.ner` and map model labels to entity types.
   - MUST provide source model name in explanations.

## Context Enhancer
Context enhancement boosts or lowers scores based on nearby terms.

Rules:
- Enhancers MUST declare required capabilities (e.g., lemma).
- Enhancers MUST operate within configurable token or byte windows.
- Enhancers MUST emit a `ContextBoost` explanation.

Example enhancement logic:

```
base_score = 0.6
context_terms = ["patient", "name"]
matched = ["patient"]
boost = 0.2
final = 0.8
```

## Decision Engine

### Thresholding
Each entity type MUST have a configurable score threshold. Candidates below the threshold MUST be discarded.

### Overlap Resolution
When candidates overlap, the decision engine MUST apply deterministic rules in this order:

1. Prefer higher score.
2. If scores are equal within epsilon, prefer validator-backed candidates.
3. If still tied, prefer longer span.
4. If still tied, prefer earlier start offset.

The resolved set MUST be sorted by start offset.

### Explainability
The final detections MUST include the chosen explanation and any boosts applied.

## Anonymization

### Operators
The anonymizer MUST support at least:
- Redact
- Mask
- Replace
- Hash

```rust
pub enum Operator {
  Redact,
  Mask { char: char, from_end: usize },
  Replace { with: String },
  HashSha256 { salt: String },
}
```

### Transform Rules
- Transformations MUST preserve the order of detections.
- Output MUST include mapping from original span to replacement.
- Overlapping detections MUST be resolved before anonymization.

## Policy Configuration
Policies MUST be expressible as static configuration. The configuration MUST include:
- Enabled entity types.
- Per-entity thresholds.
- Per-language capability overrides.
- Per-entity context keyword lists.

## Performance Requirements
The system MUST be optimized for CPU-only execution. Requirements:
- No mandatory GPU dependencies.
- Tokenization and regex passes MUST be linear in input size.
- NER MUST support batching and must expose configurable maximum input length.
- Memory usage MUST be bounded by input size plus model overhead.

Implementations SHOULD expose performance diagnostics (timings per stage).

## Security and Privacy
- Input text MUST be processed in-memory by default.
- Implementations MUST provide an option to disable artifact retention.
- Logs MUST exclude raw input by default; if enabled, logs MUST be explicit.

## Public API

### Library API
The core API MUST provide:

```rust
pub struct Analyzer { /* opaque */ }

impl Analyzer {
  pub fn analyze(&self, text: &str, language: Language) -> Result<AnalyzeResult>;
}

pub struct AnalyzeResult {
  pub language: Language,
  pub entities: Vec<Detection>,
  pub capabilities: Capabilities,
}

pub struct Anonymizer;

impl Anonymizer {
  pub fn anonymize(text: &str, result: &AnalyzeResult, cfg: &AnonymizeConfig) -> AnonymizeResult;
}
```

### Service API (Optional)
If exposed as a service, the API MUST include:

- `POST /analyze`
- `POST /anonymize`

Example request:

```json
{
  "text": "Contact John Doe at john@example.com",
  "language": "en",
  "entities": ["Email", "Person"],
  "thresholds": {"Email": 0.5, "Person": 0.7}
}
```

Example response:

```json
{
  "language": "en",
  "capabilities": {"token_offsets": true, "lemma": true, "pos": true, "ner": true, "sentences": true},
  "entities": [
    {
      "entity_type": "Email",
      "start": 24,
      "end": 40,
      "score": 0.98,
      "recognizer": "regex_email",
      "explanation": {"Regex": {"pattern_name": "email"}}
    }
  ]
}
```

## Extensibility

### Adding a Language
To add a language, an implementation MUST:
1. Provide a language profile with capabilities.
2. Provide tokenization and offsets.
3. Provide context keyword lists (may be empty).
4. Optionally provide lemma/POS and NER.

### Adding a Recognizer
Recognizers MUST declare supported entities and required capabilities. If required capabilities are absent, the recognizer MUST be disabled, not errored.

### Adding a Model
NER models MUST include:
- Label mapping table.
- Alignment strategy.
- Score calibration parameters.

## Conformance and Testing
A conformant implementation MUST:
- Pass offset stability tests (no span drift).
- Pass overlap resolution tests for defined edge cases.
- Demonstrate controlled degradation behavior.
- Provide language coverage metadata.

A test suite SHOULD include:
- Synthetic inputs with known offsets.
- Multi-language fixtures.
- Adversarial overlap cases.
- Performance benchmarks on CPU.

## Minimal Sequence Diagram

```
Client -> Analyzer: analyze(text, lang)
Analyzer -> NLP Engine: analyze(text, lang)
NLP Engine -> Analyzer: NlpArtifacts
Analyzer -> Recognizers: analyze(text, artifacts)
Recognizers -> Analyzer: candidates
Analyzer -> Context Enhancer: enhance(candidates)
Context Enhancer -> Analyzer: boosted candidates
Analyzer -> Decision Engine: resolve(candidates)
Decision Engine -> Analyzer: detections
Analyzer -> Client: AnalyzeResult
```

## Appendix A: Language Capability Matrix

The capability matrix defines supported features per language. Implementations MUST expose this
matrix through configuration and SHOULD include it in diagnostics for auditability.

Legend:
- T = token_offsets
- L = lemma
- P = pos
- N = ner
- S = sentences

```
Language  T  L  P  N  S  Notes
--------  -  -  -  -  -  --------------------------------------------
en        Y  Y  Y  Y  Y  Full pipeline, default reference profile
de        Y  Y  Y  Y  Y  Full pipeline, default reference profile
es        Y  Y  Y  Y  Y  Full pipeline, default reference profile
fr        Y  N  N  Y  N  Token + NER; context uses surface terms
it        Y  N  N  Y  N  Token + NER; context uses surface terms
nl        Y  N  N  Y  N  Token + NER; context uses surface terms
pt        Y  N  N  Y  N  Token + NER; context uses surface terms
sv        Y  N  N  N  N  Regex and dictionary only
pl        Y  N  N  N  N  Regex and dictionary only
```

Rules:
- A language profile MUST exist for every supported language.
- A language MAY be offered with partial capabilities as long as controlled degradation rules are
  applied.
- If only token_offsets are available, regex, dictionary, and validator recognizers MUST still run.

## Appendix B: Service JSON Schemas

The service schema defines the JSON request/response contract. Implementations MUST preserve
field names and semantics. Fields marked optional MAY be omitted.

### Analyze Request

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "worka.pii.analyze.request",
  "type": "object",
  "required": ["text", "language"],
  "properties": {
    "text": { "type": "string", "minLength": 1 },
    "language": { "type": "string", "minLength": 2 },
    "entities": {
      "type": "array",
      "items": { "type": "string" }
    },
    "thresholds": {
      "type": "object",
      "additionalProperties": { "type": "number", "minimum": 0, "maximum": 1 }
    },
    "include_artifacts": { "type": "boolean", "default": false }
  },
  "additionalProperties": false
}
```

### Analyze Response

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "worka.pii.analyze.response",
  "type": "object",
  "required": ["language", "capabilities", "entities"],
  "properties": {
    "language": { "type": "string" },
    "capabilities": {
      "type": "object",
      "required": ["token_offsets", "lemma", "pos", "ner", "sentences"],
      "properties": {
        "token_offsets": { "type": "boolean" },
        "lemma": { "type": "boolean" },
        "pos": { "type": "boolean" },
        "ner": { "type": "boolean" },
        "sentences": { "type": "boolean" }
      },
      "additionalProperties": false
    },
    "entities": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["entity_type", "start", "end", "score", "recognizer", "explanation"],
        "properties": {
          "entity_type": { "type": "string" },
          "start": { "type": "integer", "minimum": 0 },
          "end": { "type": "integer", "minimum": 0 },
          "score": { "type": "number", "minimum": 0, "maximum": 1 },
          "recognizer": { "type": "string" },
          "explanation": { "type": "object" }
        },
        "additionalProperties": false
      }
    },
    "artifacts": {
      "type": "object",
      "description": "Optional artifacts when include_artifacts is true."
    }
  },
  "additionalProperties": false
}
```

### Anonymize Request

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "worka.pii.anonymize.request",
  "type": "object",
  "required": ["text", "language", "operators"],
  "properties": {
    "text": { "type": "string", "minLength": 1 },
    "language": { "type": "string", "minLength": 2 },
    "entities": {
      "type": "array",
      "items": { "type": "string" }
    },
    "operators": {
      "type": "object",
      "properties": {
        "default": { "type": "object" },
        "per_entity": { "type": "object" }
      },
      "additionalProperties": false
    }
  },
  "additionalProperties": false
}
```

### Anonymize Response

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "worka.pii.anonymize.response",
  "type": "object",
  "required": ["text", "items"],
  "properties": {
    "text": { "type": "string" },
    "items": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["entity_type", "start", "end", "replacement"],
        "properties": {
          "entity_type": { "type": "string" },
          "start": { "type": "integer", "minimum": 0 },
          "end": { "type": "integer", "minimum": 0 },
          "replacement": { "type": "string" }
        },
        "additionalProperties": false
      }
    }
  },
  "additionalProperties": false
}
```

## Appendix C: Conformance Test Matrix

The conformance suite defines required tests. Implementations MUST pass all tests in the
"Required" column to claim compliance.

```
ID   Category                 Required  Description
---  -----------------------  --------  --------------------------------------------
T01  Offset stability         Yes       Offsets must match original byte positions
T02  No split codepoints      Yes       Offsets must not split UTF-8 codepoints
T03  Determinism              Yes       Same input yields identical output
T04  Overlap resolution       Yes       Conflicts resolved by specified precedence
T05  Thresholding             Yes       Entities below threshold excluded
T06  Regex recognizers        Yes       Email/phone/ip/url/domain/uuid/vin patterns detected reliably
T07  Validator recognizers    Yes       Luhn/IBAN/SSN/ITIN/routing/IMEI validation applied correctly
T08  Dictionary recognizers   Yes       Dictionary hits with offsets and explanations
T09  Context enhancer lemma   Yes       Lemma-based boost when lemma capability is true
T10  Context enhancer fallback Yes      Surface-term boost when lemma is false
T11  NER disabled             Yes       NER recognizers disabled without capability
T12  NER enabled              No        NER spans mapped to detections (if available)
T13  Sentences missing        Yes       Sentence context falls back to token window
T14  Anonymizer redact        Yes       Redact replaces spans with fixed token
T15  Anonymizer mask          Yes       Mask preserves length and suffix behavior
T16  Anonymizer replace        Yes      Replace uses per-entity operator mapping
T17  Anonymizer hash          Yes       Hash operator stable given same salt
T18  CPU performance          Yes       Benchmarks meet configured latency targets
T19  Capability report        Yes       Output includes capability metadata
T20  Language profile         Yes       Unknown language handled deterministically
```

Test fixtures MUST include EN, DE, and ES, and SHOULD include at least one partial-capability
language to validate controlled degradation paths.
