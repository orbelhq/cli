use crate::check::shop::{assert_accepted, check, shop};
use crate::sandbox::Sandbox;

/// A class and what follows its name.
pub(crate) type Declared<'text> = (&'text str, &'text str);

pub(crate) const VIEW: &str = "extends \\Orbel\\Application\\View";
pub(crate) const AGGREGATE: &str = "extends \\Orbel\\Domain\\AggregateRoot";
pub(crate) const VALUE: &str = "extends \\Orbel\\Domain\\ValueObject";
pub(crate) const LIST: &str = "#[\\Orbel\\Domain\\ListOf";

/// `Invoice` is an aggregate, which holds the entity `Installment` and the value `Payer`.
pub(crate) fn invoices() -> Sandbox {
    let shop = shop();
    for (class, rest) in [
        ("class InvoiceId", "extends \\Orbel\\Domain\\Identifier {}"),
        (
            "abstract class Key",
            "extends \\Orbel\\Domain\\Identifier {}",
        ),
        ("class PayerId", "extends Key {}"),
        ("class InstallmentId", "extends Key {}"),
        ("class Payer", &format!("{VALUE} {{ public PayerId $id; }}")),
        ("class Installment", "{ public InstallmentId $id; }"),
        (
            "class Label",
            "{ public InvoiceId $id; public LabelId $name; }",
        ),
        ("class LabelId", "{}"),
        ("abstract class Paper", &format!("{AGGREGATE} {{}}")),
        (
            "class Invoice",
            &format!(
                "extends Paper {{ public InvoiceId $id; public Payer $payer; \
                 {LIST}(Installment::class)] private(set) array $installments; }}"
            ),
        ),
    ] {
        write(&shop, "Domain", (class, rest));
    }

    shop
}

pub(crate) fn write(shop: &Sandbox, layer: &str, (class, rest): Declared<'_>) {
    let name = class.rsplit(' ').next().unwrap();
    let import = "use App\\Orders\\Domain\\{Installment, Invoice, InvoiceId, Label, Payer};";
    let import = if layer == "Domain" { "" } else { import };
    shop.write(
        &format!("src/Orders/{layer}/{name}.php"),
        &format!("<?php namespace App\\Orders\\{layer};\n{import}\n{class} {rest}"),
    );
}

pub(crate) fn assert_accepts(layer: &str, class: Declared<'_>) {
    let shop = invoices();
    write(&shop, layer, class);

    assert_accepted(&shop);
}

pub(crate) fn assert_answers(layer: &str, class: Declared<'_>, answer: &str) {
    let shop = invoices();
    write(&shop, layer, class);
    let name = class.0.rsplit(' ').next().unwrap();

    assert_eq!(
        check(&shop).trim_end(),
        format!("src/Orders/{layer}/{name}.php:3: {answer}"),
        "{}",
        class.1
    );
}
