mod common;

use std::sync::Arc;

use mcp_repo_mind::index::Index;
use mcp_repo_mind::rank::RankCache;
use mcp_repo_mind::rank::cache::CACHE_SLOTS;

fn sample() -> Index {
    common::index_of(&[
        ("src/a.rs", "pub fn alpha() {}\n"),
        ("src/b.rs", "fn main() {\n    alpha();\n}\n"),
        ("lib/c.rs", "pub fn gamma() {}\n"),
    ])
}

#[test]
fn hits_return_the_same_ranking() {
    let index = sample();
    let cache = RankCache::new();
    assert!(cache.is_empty());
    let first = cache.get(&index, "");
    let second = cache.get(&index, "");
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(cache.len(), 1);

    let scoped = cache.get(&index, "src");
    assert_eq!(scoped.scope, "src");
    assert!(!Arc::ptr_eq(&first, &scoped));
    assert_eq!(cache.len(), 2);
}

#[test]
fn new_generation_replaces_old_entries() {
    let index = sample();
    let cache = RankCache::new();
    let old = cache.get(&index, "");
    cache.get(&index, "src");

    let next = Index::new(index.files.clone(), false, 0, index.generation + 1);
    let fresh = cache.get(&next, "");
    assert_eq!(fresh.generation, next.generation);
    assert!(!Arc::ptr_eq(&old, &fresh));
    assert_eq!(cache.len(), 1);
}

#[test]
fn keeps_at_most_the_slot_limit() {
    let index = sample();
    let cache = RankCache::new();
    let scopes = ["", "src", "lib", "src/a.rs", "src/b.rs", "lib/c.rs"];
    let first = cache.get(&index, scopes[0]);
    for scope in &scopes[1..] {
        cache.get(&index, scope);
    }
    assert_eq!(cache.len(), CACHE_SLOTS);
    let again = cache.get(&index, scopes[0]);
    assert!(!Arc::ptr_eq(&first, &again), "oldest entry was evicted");
    let newest = cache.get(&index, scopes[5]);
    assert_eq!(newest.scope, "lib/c.rs");
    assert_eq!(cache.len(), CACHE_SLOTS);
}
