use serde_json::json;

use super::{list_of, project};

const FOLDER: &str = "src/Loans/Domain/Errors";

fn list_with(classes: &[(&str, &str)]) -> String {
    let project = project(&json!({}));

    for (name, code) in classes {
        let code = format!(
            "<?php\nnamespace App\\Loans\\Domain\\Errors;\n\
             use Orbel\\Domain\\Error\\{{Conflict, Missing}};\n{code}"
        );
        project.write(&format!("{FOLDER}/{name}.php"), &code);
    }

    list_of(&project)
}

fn refusal(name: &str, sentence: &str) -> String {
    format!("final class {name} extends Conflict {{ protected $message = {sentence}; }}")
}

#[test]
fn shows_the_sentence_of_each_refusal_in_the_same_order_everywhere() {
    assert_eq!(
        list_with(&[
            (
                "ShopClosed",
                &refusal("ShopClosed", "'The shop is closed.'")
            ),
            (
                "BookLost",
                &refusal("BookLost", "'This book ' . 'is lost.'")
            ),
            ("LoanTooLong", &refusal("LoanTooLong", "'One.\n    Two.'")),
        ]),
        "\
Loans
- refuses: This book is lost. (book_lost)
- refuses: One. Two. (loan_too_long)
- refuses: The shop is closed. (shop_closed)
"
    );
}

#[test]
fn shows_only_the_code_of_a_sentence_that_is_written_elsewhere() {
    let by_constant = refusal("BookLost", "'At most ' . self::MOST");
    let without_sentence = "final class LoanNotFound extends Missing {}";

    assert_eq!(
        list_with(&[
            ("BookLost", &by_constant),
            ("LoanNotFound", without_sentence)
        ]),
        "Loans\n- refuses: book_lost\n- refuses: loan_not_found\n"
    );
}

#[test]
fn shows_only_what_a_caller_can_receive() {
    let lost = "final class BookLost extends LoanRefusal { protected $message = 'Lost.'; }";

    assert_eq!(
        list_with(&[
            (
                "LoanRefusal",
                "abstract class LoanRefusal extends Conflict {}"
            ),
            ("BookLost", lost),
            ("Reason", "enum Reason { case Lost; }"),
        ]),
        "Loans\n- refuses: Lost. (book_lost)\n"
    );
}
