use fitness_domain::fitness::readiness::{Maker, PhoneFacts, Problem, Warning, check};

fn ready() -> PhoneFacts {
    PhoneFacts {
        has_gps: true,
        precise: true,
        approximate: true,
        location_on: true,
        notifications_on: true,
        location_power_save_mode: 0,
        background_restricted: false,
        manufacturer: "Google".into(),
    }
}

#[test]
fn a_ready_phone_has_nothing_to_say() {
    let result = check(&ready());
    assert_eq!((result.problem, result.asks_permission, result.maker), (None, false, Maker::Other));
    assert!(result.warnings.is_empty());
}

#[test]
fn a_missing_receiver_comes_before_a_switched_off_one() {
    let off = PhoneFacts { location_on: false, ..ready() };
    assert_eq!(check(&off).problem, Some(Problem::LocationOff));
    assert_eq!(check(&PhoneFacts { has_gps: false, ..off }).problem, Some(Problem::NoGps));
}

#[test]
fn the_approximate_location_is_not_enough() {
    assert!(check(&PhoneFacts { precise: false, ..ready() }).asks_permission);
}

#[test]
fn every_warning_is_listed_in_order() {
    let facts = PhoneFacts {
        notifications_on: false,
        background_restricted: true,
        location_power_save_mode: 1,
        ..ready()
    };
    let all = [Warning::ScreenOffStopsGps, Warning::BackgroundRestricted, Warning::NotificationsOff];
    assert_eq!(check(&facts).warnings, all);
    // 3: only apps in the foreground, and this one records as a foreground service.
    for (mode, warns) in [(0, false), (1, true), (2, true), (3, false), (4, true)] {
        let facts = PhoneFacts { location_power_save_mode: mode, ..ready() };
        assert_eq!(!check(&facts).warnings.is_empty(), warns, "{mode}");
    }
}

#[test]
fn makers_are_found_by_every_name() {
    for (name, maker) in [
        ("samsung", Maker::Samsung),
        ("Xiaomi", Maker::Xiaomi),
        ("Redmi", Maker::Xiaomi),
        ("POCO", Maker::Xiaomi),
        ("OPPO", Maker::Oppo),
        ("realme", Maker::Oppo),
        ("OnePlus", Maker::Oppo),
        ("vivo", Maker::Vivo),
        ("HUAWEI", Maker::Huawei),
        ("HONOR", Maker::Huawei),
        ("", Maker::Other),
    ] {
        let facts = PhoneFacts { manufacturer: name.into(), ..ready() };
        assert_eq!(check(&facts).maker, maker, "{name}");
    }
}
