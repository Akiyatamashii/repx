use std::fs;
use std::path::PathBuf;

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use rayon::prelude::*;
use repx::{ReplacementEngine, benchmark_collect_files, benchmark_load_rules};

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("benches/fixtures/repx")
}

fn bench_load_rules(c: &mut Criterion) {
    let replace_path = fixture_root().join("replace.txt");
    c.bench_function("load_rules", |b| {
        b.iter(|| {
            let rules = benchmark_load_rules(black_box(&replace_path));
            black_box(rules);
        });
    });
}

fn bench_collect_files(c: &mut Criterion) {
    let target_dir = fixture_root().join("target");
    c.bench_function("collect_files", |b| {
        b.iter(|| {
            let files = benchmark_collect_files(black_box(&target_dir));
            black_box(files);
        });
    });
}

fn bench_apply_replacements_single(c: &mut Criterion) {
    let replace_path = fixture_root().join("replace.txt");
    let sample_path = fixture_root().join("target/root.csv");
    let rules = benchmark_load_rules(&replace_path);
    let engine = ReplacementEngine::new(&rules).expect("benchmark fixture should have valid rules");
    let sample = fs::read_to_string(sample_path).expect("benchmark sample should be valid utf-8");

    c.bench_function("apply_replacements_single", |b| {
        b.iter(|| {
            let (output, count) = engine.apply(black_box(sample.as_str()));
            black_box((output, count));
        });
    });
}

fn bench_apply_replacements_batch(c: &mut Criterion) {
    let replace_path = fixture_root().join("replace.txt");
    let target_dir = fixture_root().join("target");
    let rules = benchmark_load_rules(&replace_path);
    let engine = ReplacementEngine::new(&rules).expect("benchmark fixture should have valid rules");
    let files = benchmark_collect_files(&target_dir);
    let samples: Vec<String> = files
        .iter()
        .map(|path| fs::read_to_string(path).expect("benchmark sample should be valid utf-8"))
        .collect();

    c.bench_function("apply_replacements_batch", |b| {
        b.iter(|| {
            let mut total_replacements = 0usize;
            for sample in black_box(&samples) {
                let (_, count) = engine.apply(sample);
                total_replacements += count;
            }
            black_box(total_replacements);
        });
    });
}

fn bench_apply_replacements_parallel(c: &mut Criterion) {
    let replace_path = fixture_root().join("replace.txt");
    let target_dir = fixture_root().join("target");
    let rules = benchmark_load_rules(&replace_path);
    let engine = ReplacementEngine::new(&rules).expect("benchmark fixture should have valid rules");
    let files = benchmark_collect_files(&target_dir);
    let samples: Vec<String> = files
        .iter()
        .map(|path| fs::read_to_string(path).expect("benchmark sample should be valid utf-8"))
        .collect();

    c.bench_function("apply_replacements_parallel", |b| {
        b.iter(|| {
            let total_replacements: usize = samples
                .par_iter()
                .map(|sample| engine.apply(black_box(sample)).1)
                .sum();
            black_box(total_replacements);
        });
    });
}

criterion_group!(
    benches,
    bench_load_rules,
    bench_collect_files,
    bench_apply_replacements_single,
    bench_apply_replacements_batch,
    bench_apply_replacements_parallel
);
criterion_main!(benches);
