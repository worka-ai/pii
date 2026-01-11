use criterion::{criterion_group, criterion_main, Criterion};
use pii::nlp::SimpleNlpEngine;
use pii::presets::default_recognizers;
use pii::{Analyzer, PolicyConfig};
use pii::types::Language;

fn bench_analyze(c: &mut Criterion) {
    let analyzer = Analyzer::new(
        Box::new(SimpleNlpEngine::default()),
        default_recognizers(),
        Vec::new(),
        PolicyConfig::default(),
    );
    let text = "Contact Jane at jane@example.com and +1 415-555-1212. IP 10.0.0.5.";
    c.bench_function("analyze_basic", |b| {
        b.iter(|| analyzer.analyze(text, &Language::from("en")).unwrap());
    });
}

criterion_group!(benches, bench_analyze);
criterion_main!(benches);
