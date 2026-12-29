use crate::check::shop::{
    ACTION, ENTITY, REPOSITORY, action, assert_accepted, assert_refused, entity, shop,
};

#[test]
fn keeps_the_time_out_of_the_business() {
    for code in [
        "new \\DateTimeImmutable();",
        "new \\DateTimeImmutable('now');",
        "new \\DateTimeImmutable('2027');",
        "new \\DateTimeImmutable('+1000 days');",
        "new \\DateTimeImmutable(timezone: $zone);",
        "new \\DateTime('-1 day');",
        "date_create_immutable('tomorrow');",
        "time();",
        "$clock = time(...);",
        "hrtime(true);",
        "date('Y');",
        "getdate();",
        "mktime(12);",
        "strtotime('tomorrow');",
        "new \\DateTimeImmutable('now +1000 days');",
        "new \\DateTimeImmutable('12:00:00.000000');",
        "new \\DateTimeImmutable(\"+$days days\");",
        "new \\DateTimeImmutable('+' . $days . ' days');",
        "\\DateTimeImmutable::createFromFormat('Y-m-d', '2028-01-01');",
        "\\DateTimeImmutable::createFromFormat('H:i', '10:00');",
        "date_create_immutable_from_format('Y-m-d', '2028-01-01');",
    ] {
        assert_refused(ENTITY, &entity("", code), &["the time", "(C7)"]);
        assert_refused(ACTION, &action("", code), &["the time", "(C7)"]);
    }
}

#[test]
fn keeps_chance_out_of_the_business() {
    for code in [
        "\\random_int(1, 6);",
        "shuffle($lines);",
        "new \\Random\\Randomizer();",
    ] {
        assert_refused(ENTITY, &entity("", code), &["chance", "(C7)"]);
        assert_refused(ACTION, &action("", code), &["chance", "(C7)"]);
    }
}

#[test]
fn accepts_a_date_that_is_written_or_received() {
    let shop = shop();
    for code in [
        "new \\DateTimeImmutable('2028-01-01');",
        "new \\DateTimeImmutable('20280101');",
        "new \\DateTimeImmutable('1 January 2028');",
        "new \\DateTimeImmutable('01/31/2028');",
        "new \\DateTimeImmutable('@0');",
        "new \\DateTimeImmutable($now);",
        "new \\DateTimeImmutable(\"$year-01-01\");",
        "new \\DateTimeImmutable('01.12.2028');",
        "new \\DateTimeImmutable('2028-01-01T10:00:00+00:00');",
        "\\DateTimeImmutable::createFromFormat('!Y-m-d', '2028-01-01');",
        "\\DateTimeImmutable::createFromFormat('Y-m-d H:i', '2028-01-01 10:00');",
        "\\DateTimeImmutable::createFromFormat('U', '0');",
        "\\DateTimeImmutable::createFromFormat(\\DATE_ATOM, $text);",
        "date(...$parts);",
        "date('Y', $seconds);",
        "gmdate('c', 0);",
        "getdate($seconds);",
        "mktime(0, 0, 0, 1, 1, 2028);",
        "strtotime('2028-01-01');",
        "strtotime('+1 day', $seconds);",
        "date_create_immutable('2028-01-01');",
    ] {
        shop.write(ENTITY, &entity("", code));
        assert_accepted(&shop);
    }
}

#[test]
fn lets_the_infrastructure_read_the_time_and_use_chance() {
    let shop = shop();
    shop.write(
        REPOSITORY,
        "<?php namespace App\\Orders\\Infrastructure; final class SqlOrderRepository { public function find() { return [time(), random_int(1, 6)]; } }",
    );

    assert_accepted(&shop);
}
