use super::{ENTITY, function};
use crate::check::shop::{assert_accepts, assert_refused};

#[test]
fn a_function_has_two_levels_of_nesting() {
    let blocks = [
        "if ($a) {}",
        "if ($a): endif;",
        "while ($a) { $a--; }",
        "try { $a++; } finally {}",
        "$b = match ($a) { default => 1 };",
        "$b = function () {};",
    ];

    for block in blocks {
        let once = format!("foreach ($a as $b) {{ {block} }}");
        assert_accepts(ENTITY, &function(&once));
        assert_refused(
            ENTITY,
            &function(&format!("if ($b) {{ {once} }}")),
            &["add() has 3 levels of nesting, and the limit is 2. Send the abnormal case"],
        );
    }
}

#[test]
fn what_follows_a_case_or_finally_is_one_level_deeper() {
    for code in [
        "switch ($a) { case 1: if ($b) {} }",
        "try {} finally { if ($a) { if ($b) {} } }",
    ] {
        assert_refused(ENTITY, &function(code), &["add() has 3 levels of nesting"]);
    }
}

#[test]
fn a_function_has_ten_paths() {
    let paths = [
        "if ($a) {}",
        "$b = $a ? 1 : 2;",
        "$b = $a ?? 1;",
        "$b ??= 1;",
        "$b = $a?->b;",
        "$b = $a?->b();",
        "try {} catch (Error) {}",
        "$b = match ($a) { 1 => 2, default => 3 };",
        "switch ($a) { case 1: default: }",
    ];

    for path in paths {
        assert_accepts(ENTITY, &function(&path.repeat(9)));
        assert_refused(
            ENTITY,
            &function(&path.repeat(10)),
            &["add() has 11 paths, and the limit is 10. Make some of its cases a function"],
        );
    }
}

#[test]
fn each_branch_of_an_if_is_a_path() {
    let code = format!("if ($a) {{}} {}", "elseif ($b) {} ".repeat(10));

    assert_refused(ENTITY, &function(&code), &["add() has 12 paths"]);
}

/// Simple conditions, which cost one point each, complete the code up to the limit.
fn assert_costs(cost: usize, code: &str) {
    let with = |points: usize| function(&format!("{code}{}", "$a = $a || $b;".repeat(points)));

    assert_accepts(ENTITY, &with(15 - cost));
    assert_refused(
        ENTITY,
        &with(16 - cost),
        &["has a cognitive complexity of 16, and the limit is 15. Send the abnormal cases"],
    );
}

#[test]
fn a_block_inside_another_costs_more() {
    let costs = [
        (2, "if ($a) {} else {}"),
        (2, "if ($a) {} elseif ($b) {}"),
        (3, "if ($a) { if ($b) {} }"),
        (3, "switch ($a) { case 1: $b = $b ? 1 : 2; }"),
        (2, "switch ($a) { case $a && $b: }"),
        (3, "try {} catch (Error) { while ($a) { $a--; } }"),
        (2, "foreach ($a as $b) { break 1; }"),
        (2, "foreach ($a as $b) { continue 1; }"),
        (2, "while ($a && $b) { $a--; }"),
        (3, "if ($a) { switch ($b) {} }"),
        (1, "goto end; end:"),
    ];

    for (cost, code) in costs {
        assert_costs(cost, code);
    }
}

#[test]
fn a_decision_inside_an_expression_costs_too() {
    for (cost, code) in [
        (3, "$b = $a ? ($b ? 1 : 2) : 3;"),
        (2, "$b = function () { if (true) {} };"),
        (2, "$b = fn () => true ? 1 : 2;"),
        (1, "$b = $a && $b && $a === 1 && $b;"),
        (2, "$b = $a && ($b && $a);"),
        (3, "$b = $a || $b && $a || $b;"),
        (1, "$b = $a and $b and $a;"),
        (1, "$b = match (true) { $a && $b => 1, default => 2 };"),
        (1, "$b = match ($a && $b) { default => 2 };"),
        (1, "$b = ($a or $b);"),
        (0, "$b = match ($a) { 1 => 2, default => 3 };"),
    ] {
        assert_costs(cost, code);
    }
}
