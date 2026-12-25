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
fn email_and_codes() {
    assert_eq!(email(" An@Example.Test ").unwrap(), "an@example.test");
    for bad in ["", "an", "@example.test", "an@", "an@test", "a n@example.test", "a@b@c.d", "a@b..c"] {
        assert!(email(bad).is_err(), "{bad}");
    }
    assert_eq!(email_code("123 456").unwrap(), "123456");
    assert!(email_code("12345a").is_err());
    assert_eq!(invite_code("abcde-fghjk").unwrap(), "ABCDEFGHJK");
    assert!(invite_code("ABCDEFGHI0").is_err());
    assert!(new_password("123456789").is_err());
    assert!(new_password("1234567890").is_ok());
    assert!(new_password(&"a".repeat(73)).is_err());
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
