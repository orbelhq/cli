mod complexity;
mod functions;

use crate::check::shop::{assert_accepts, assert_refused, refusals};

pub(super) const ENTITY: &str = "src/Orders/Domain/Total.php";

pub(super) fn class(members: &str) -> String {
    format!("<?php\n\nnamespace App\\Orders\\Domain;\n\nfinal class Total\n{{\n{members}\n}}\n")
}

pub(super) fn function(body: &str) -> String {
    class(&format!("public function add($a, $b): int\n{{\n{body}\n}}"))
}

fn parameters(count: usize) -> String {
    let names: Vec<String> = (0..count).map(|number| format!("int $p{number}")).collect();

    names.join(", ")
}

#[test]
fn a_function_receives_three_values() {
    let other = "public function size(): int { return 0; }";
    let with = |count| {
        class(&format!(
            "public function add({}): void {{}}\n{other}",
            parameters(count)
        ))
    };

    assert_accepts(ENTITY, &with(3));
    assert_eq!(
        refusals(ENTITY, &with(4)),
        "src/Orders/Domain/Total.php:7: add() has 4 parameters, and the limit is 3. Name the \
         value that groups those that go together, and never hide them in an array. (C14)\n"
    );
}

#[test]
fn what_creates_an_object_receives_seven() {
    let creations = [
        "private function __construct({}) { $this->check(); }",
        "public static function place({}): self { return new self(); }",
        "public static function place({}): static { return new static(); }",
        "public static function place({}): total { return new Total(); }",
        "public static function place({}): \\App\\Orders\\Domain\\Total { return new Total(); }",
        "public static function place({}): ?self { return null; }",
    ];

    for creation in creations {
        let with = |count| class(&creation.replace("{}", &parameters(count)));

        assert_accepts(ENTITY, &with(7));
        assert_refused(ENTITY, &with(8), &["has 8 parameters, and the limit is 7"]);
    }
}

#[test]
fn a_static_function_that_creates_something_else_receives_three() {
    let code = class(&format!(
        "public static function add({}): int {{ return 1; }}",
        parameters(4)
    ));

    assert_refused(
        ENTITY,
        &code,
        &["add() has 4 parameters, and the limit is 3"],
    );
}

#[test]
fn a_class_that_only_carries_data_has_no_limit() {
    let constructor = format!("public function __construct({}) {{}}", parameters(9));

    assert_accepts(ENTITY, &class(&constructor));
    assert_refused(
        ENTITY,
        &class(&format!(
            "{constructor}\npublic function close(): void {{}}"
        )),
        &["__construct() has 9 parameters, and the limit is 7"],
    );
}

#[test]
fn a_closure_receives_three_values_too() {
    for closure in ["fn({}) => 1", "function ({}) { return 1; }"] {
        let code = function(&format!(
            "return {};",
            closure.replace("{}", &parameters(4))
        ));

        assert_refused(
            ENTITY,
            &code,
            &["a closure has 4 parameters, and the limit is 3"],
        );
    }
}

#[test]
fn a_function_has_twenty_lines_without_the_blank_ones_and_the_comments() {
    let with = |lines| function(&format!("// Why.\n\n{}", "$a++;\n".repeat(lines)));

    assert_accepts(ENTITY, &with(20));
    assert_refused(
        ENTITY,
        &with(21),
        &[":7: add() has 21 lines of code, and the limit is 20. Name one of its steps"],
    );
}

#[test]
fn a_blank_line_inside_a_text_is_not_counted() {
    let text = format!("$a = <<<TEXT\n{}TEXT;", "a\n\n".repeat(18));

    assert_accepts(ENTITY, &function(&text));
}

#[test]
fn a_file_has_two_hundred_lines_without_the_blank_ones_and_the_comments() {
    let with = |count| {
        let constants: Vec<String> = (0..count)
            .map(|number| format!("const A{number} = 1;\n"))
            .collect();

        class(&format!("/* One\n\ntwo */\n{}", constants.join("\n")))
    };

    assert_accepts(ENTITY, &with(196));
    assert_refused(
        ENTITY,
        &with(197),
        &[":1: this file has 201 lines of code, and the limit is 200. It has two reasons"],
    );
}

#[test]
fn the_same_limits_hold_in_a_test() {
    let code = format!(
        "<?php\nfinal class OrderTest {{ private function order({}): void {{}} }}",
        parameters(4)
    );

    assert_refused(
        "tests/Orders/OrderTest.php",
        &code,
        &[":2: order() has 4 parameters, and the limit is 3"],
    );
}
