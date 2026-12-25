use fitness_domain::social::*;
use jiff::civil::date;

#[test]
fn usernames() {
    assert_eq!(username(" An_Nguyen.9 ").unwrap(), "an_nguyen.9");
    for bad in ["ab", "", "có_dấu", "has space", "a-b-c", &"a".repeat(31)] {
        assert!(username(bad).is_err(), "{bad}");
    }
    assert_eq!(search_prefix("@An_").unwrap(), "an_");
    for bad in ["an", "a%b%", ""] {
        assert!(search_prefix(bad).is_err(), "{bad}");
    }
}

#[test]
fn text_limits_count_characters() {
    assert_eq!(caption("  ").unwrap(), None);
    assert_eq!(caption(&"ạ".repeat(1000)).unwrap().unwrap().chars().count(), 1000);
    assert_eq!(caption(&"a".repeat(1001)).unwrap_err().reason, "tooLong");
    assert_eq!(comment(" ").unwrap_err().reason, "required");
    assert_eq!(comment("a\nb").unwrap(), "a\nb");
    assert!(comment("a\0b").is_err());
}

#[test]
fn invite_codes() {
    assert_eq!(invite_code("abcde-fghjk").unwrap(), "ABCDEFGHJK");
    assert!(invite_code("ABCDEFGHI0").is_err());
}

#[test]
fn adults_only() {
    let today = date(2026, 12, 25);
    assert!(confirm_adult("2008-12-25", today).is_ok());
    assert_eq!(confirm_adult("2008-12-26", today).unwrap_err().reason, "tooYoung");
    assert!(confirm_adult("2008-02-29", date(2026, 2, 28)).is_err());
    assert!(confirm_adult("2008-02-29", date(2026, 3, 1)).is_ok());
    for bad in ["", "2027-01-01", "1800-01-01", "2000-13-01"] {
        assert_eq!(confirm_adult(bad, today).unwrap_err().reason, "format", "{bad}");
    }
}

#[test]
fn texts_of_groups_and_events() {
    assert_eq!(group_name(" Nhóm chạy ").unwrap(), "Nhóm chạy");
    let refused = [
        group_name(" ").unwrap_err(),
        group_name(&"a".repeat(51)).unwrap_err(),
        item_title("").unwrap_err(),
        item_title(&"a".repeat(61)).unwrap_err(),
        event_place(&"a".repeat(101)).unwrap_err(),
        event_note(&"a".repeat(301)).unwrap_err(),
        event_note("a\0").unwrap_err(),
    ];
    let expected = [
        ("name", "required"),
        ("name", "tooLong"),
        ("title", "required"),
        ("title", "tooLong"),
        ("place", "tooLong"),
        ("note", "tooLong"),
        ("note", "format"),
    ];
    assert_eq!(refused.map(|error| (error.field, error.reason)), expected);
    assert_eq!(event_place("  ").unwrap(), None);
}

#[test]
fn an_event_begins_within_a_year() {
    let now = 1_798_000_000_000;
    let minutes = |minutes: i64| event_start(now + minutes * 60_000, now).is_ok();
    assert_eq!([-6, -5, 0, 525_600, 525_601].map(minutes), [false, true, true, true, false]);
    assert!(event_start(i64::MAX, i64::MIN).is_err() && event_start(i64::MIN, i64::MAX).is_err());
}
