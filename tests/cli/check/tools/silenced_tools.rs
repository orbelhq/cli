use crate::check::shop::{assert_accepts, assert_refused, refusals};

const ENTITY: &str = "src/Orders/Domain/Total.php";

fn entity(code: &str) -> String {
    format!("<?php\n\nnamespace App\\Orders\\Domain;\n\n{code}\n")
}

#[test]
fn refuses_a_comment_that_silences_a_tool() {
    let comments = [
        "// @phpstan-ignore return.type",
        "# @phpstan-ignore-next-line",
        "/* @phpstan-ignore-line */",
        "/** @php-cs-fixer-ignore declare_strict_types */",
    ];

    for comment in comments {
        assert_refused(
            ENTITY,
            &entity(&format!("final class Total {{ {comment}\n}}")),
            &["ignore silences a tool. Remove this comment", "(X3)"],
        );
    }
}

#[test]
fn gives_the_line_inside_a_long_comment() {
    let refusal = refusals(
        ENTITY,
        &entity(
            "/**\n * One amount.\n * @phpstan-ignore class.notFound\n */\nfinal class Total {}",
        ),
    );

    assert_eq!(
        refusal,
        "src/Orders/Domain/Total.php:7: @phpstan-ignore silences a tool. Remove this comment, \
         then correct what the tool says. (X3)\n"
    );
}

#[test]
fn refuses_it_in_a_test_too() {
    assert_refused(
        "tests/Orders/OrderTest.php",
        "<?php\n// @php-cs-fixer-ignore ordered_imports\nfinal class OrderTest {}",
        &[":2: @php-cs-fixer-ignore silences a tool", "(X3)"],
    );
}

#[test]
fn lets_a_text_and_another_comment_name_these_words() {
    assert_accepts(
        ENTITY,
        &entity("// PHPStan reads this.\nfinal class Total { const WORD = '@phpstan-ignore'; }"),
    );
}
