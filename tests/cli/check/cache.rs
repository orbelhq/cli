use crate::check::shop::{ACTION, ROUTES, action, assert_accepted, assert_refused, shop};

const USE: &str =
    "only Queries and repositories use the cache. Move this code to one of them. (R4)";

/// A class of the infrastructure that receives the cache.
fn class_with_a_cache(name: &str, code: &str) -> String {
    format!(
        "<?php namespace App\\Orders\\Infrastructure; use Orbel\\Cache\\Cache; \
         final class {name} {{ public function __construct(private Cache $cache, private \
         Baskets $baskets) {{}} public function show() {{ {code} }} }}"
    )
}

fn file(name: &str) -> String {
    format!("src/Orders/Infrastructure/{name}.php")
}

#[test]
fn lets_a_read_keep_an_answer_that_a_repository_removes() {
    let shop = shop();
    for (name, code) in [
        (
            "SqlSalesQueries",
            "$this->cache->remember('best', 60, $read);",
        ),
        ("SqlSaleRepository", "$this->cache->forget('best');"),
    ] {
        shop.write(&file(name), &class_with_a_cache(name, code));
    }

    assert_accepted(&shop);
}

#[test]
fn lets_other_objects_have_methods_of_the_same_name() {
    let shop = shop();
    for (name, code) in [
        (
            "SqlSalesQueries",
            "$this->baskets->forget('best'); $basket->cache->forget('best');",
        ),
        ("SqlSaleRepository", "$this->baskets->remember('best');"),
    ] {
        shop.write(&file(name), &class_with_a_cache(name, code));
    }

    assert_accepted(&shop);
}

#[test]
fn refuses_the_cache_elsewhere() {
    let name = "StripeGateway";
    assert_refused(&file(name), &class_with_a_cache(name, ""), &[USE]);
    assert_refused(
        ROUTES,
        "<?php use Orbel\\Cache\\Cache; Cache::class;",
        &[USE],
    );
}

#[test]
fn answers_once_for_an_action_that_uses_the_cache() {
    assert_refused(
        ACTION,
        &action("use Orbel\\Cache\\Cache;", "Cache::class;"),
        &["(S3)"],
    );
}

#[test]
fn refuses_a_repository_that_keeps_an_answer() {
    let name = "SqlSaleRepository";
    for call in ["->remember", "?->remember", "->Remember"] {
        assert_refused(
            &file(name),
            &class_with_a_cache(name, &format!("$this->cache{call}('best', 60, $read);")),
            &["only Queries keep an answer in the cache. Move remember() to them. (R4)"],
        );
    }
}

#[test]
fn refuses_a_read_that_removes_an_answer() {
    let name = "SqlSalesQueries";
    assert_refused(
        &file(name),
        &class_with_a_cache(name, "$this->cache->forget('best');"),
        &["only a repository removes an answer from the cache. Call forget() after save(). (R4)"],
    );
}
