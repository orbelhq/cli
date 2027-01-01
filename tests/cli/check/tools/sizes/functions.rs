use super::{ENTITY, class, function};
use crate::check::shop::{assert_accepts, assert_refused};

const THREE_LEVELS: &str = "if (true) { if (true) { if (true) {} } }";

fn assert_measured(name: &str, code: &str) {
    assert_refused(ENTITY, code, &[&format!("{name} has 3 levels of nesting")]);
}

#[test]
fn a_function_outside_a_class_is_measured() {
    let file = |code: &str| {
        format!("<?php\nnamespace App\\Orders\\Domain;\n{code}\nfinal class Total {{}}")
    };

    assert_measured(
        "add()",
        &file(&format!("function add() {{ {THREE_LEVELS} }}")),
    );
    assert_measured(
        "a closure",
        &file(&format!("$a = function () {{ {THREE_LEVELS} }};")),
    );
}

#[test]
fn a_function_inside_another_is_measured() {
    assert_measured(
        "inner()",
        &function(&format!("function inner() {{ {THREE_LEVELS} }}")),
    );
}

#[test]
fn the_functions_of_a_property_are_measured() {
    for name in ["get", "set"] {
        let property = format!("public int $a {{ {name} {{ {THREE_LEVELS} }} }}");

        assert_measured(&format!("{name}()"), &class(&property));
    }
}

#[test]
fn the_functions_of_an_enum_are_measured() {
    let label = class(&format!(
        "public function label(): void {{ {THREE_LEVELS} }}"
    ));

    assert_measured("label()", &label.replace("final class", "enum"));
}

#[test]
fn a_closure_is_measured_with_the_function_that_holds_it() {
    let code = function(&format!("$a = function () {{ {THREE_LEVELS} }};"));

    assert_refused(ENTITY, &code, &["add() has 4 levels of nesting"]);
}

#[test]
fn a_class_without_a_name_has_its_own_functions() {
    let with = |body: &str| {
        function(&format!(
            "if ($a) {{ return new class {{ public function read() {{ {body} }} }}; }}"
        ))
    };

    assert_accepts(ENTITY, &with("if (true) { if (true) {} }"));
    assert_measured("read()", &with(THREE_LEVELS));
}

#[test]
fn what_follows_an_arrow_is_measured() {
    let eleven_paths = "$a ?? ".repeat(10) + "1";
    let property = class(&format!("public int $b {{ get => {eleven_paths}; }}"));
    let file = class("").replace("final", &format!("$b = fn () => {eleven_paths};\n\nfinal"));

    assert_refused(ENTITY, &property, &["get() has 11 paths"]);
    assert_refused(ENTITY, &file, &["a closure has 11 paths"]);
}

#[test]
fn a_closure_after_a_function_is_measured() {
    let constant = format!("const B = static function () {{ {THREE_LEVELS} }};");

    assert_measured(
        "a closure",
        &class(&format!("public function a(): void {{}}\n{constant}")),
    );
}

#[test]
fn a_class_without_a_name_can_only_carry_data() {
    let eight = "$a, $b, $c, $d, $e, $f, $g, $h";
    let data = format!("new class {{ public function __construct({eight}) {{}} }}");

    assert_accepts(
        ENTITY,
        &class(&format!(
            "public function add() {{ return {data}; }}\npublic function other() {{}}"
        )),
    );
}

#[test]
fn a_closure_in_a_constant_of_a_class_without_a_name_is_measured() {
    let constant = format!("const B = static function () {{ {THREE_LEVELS} }};");

    assert_measured(
        "a closure",
        &function(&format!("return new class {{ {constant} }};")),
    );
}

#[test]
fn a_closure_inside_an_if_outside_any_function_is_measured() {
    let condition = format!("if (true) {{ $a = function () {{ {THREE_LEVELS} }}; }}\n\nfinal");

    assert_measured("a closure", &class("").replace("final", &condition));
}

#[test]
fn an_enum_creates_itself() {
    let pick = class("public static function pick($a, $b, $c, $d): Total { return self::A; }");

    assert_accepts(ENTITY, &pick.replace("final class", "enum"));
}

#[test]
fn a_class_is_still_itself_after_a_class_without_a_name() {
    let create = "public static function place($a, $b, $c, $d): Total { return new Total(); }";
    let other = "public function other() { return new class { public int $a = 1; }; }";

    assert_accepts(ENTITY, &class(&format!("{other}\n{create}")));
}
