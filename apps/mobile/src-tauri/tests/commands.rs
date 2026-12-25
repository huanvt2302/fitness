//! A command must be named in four places. Without a permission or handler it fails only when it is used.

use std::collections::BTreeSet;

/// Not in the bindings, because they answer through a channel.
const WITHOUT_BINDING: [&str; 2] = ["run_watch", "app_watch"];

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let (_, rest) = text.split_once(start).unwrap_or_else(|| panic!("{start:?} is missing"));
    rest.split_once(end).unwrap_or_else(|| panic!("{end:?} is missing")).0
}

fn names<'a>(items: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    for item in items.map(str::trim).filter(|item| !item.is_empty()) {
        assert!(seen.insert(item.to_owned()), "{item} is listed twice");
    }
    seen
}

fn bindings() -> BTreeSet<String> {
    let commands = between(include_str!("../../src/lib/ipc/bindings.ts"), "export type Commands = {", "\n};");
    let mut all = names(commands.lines().filter_map(|line| line.split_once(": {")).map(|(name, _)| name));
    all.extend(WITHOUT_BINDING.map(str::to_owned));
    all
}

#[test]
fn every_command_is_built() {
    let list = between(include_str!("../build.rs"), "COMMANDS: &[&str] = &[", "];");
    assert_eq!(names(list.split(',').map(|name| name.trim().trim_matches('"'))), bindings());
}

#[test]
fn every_command_has_a_handler() {
    let list = between(include_str!("../src/lib.rs"), "generate_handler![", "]");
    let handled = names(list.split(',').map(|path| path.rsplit("::").next().unwrap_or(path)));
    assert_eq!(handled, bindings());
}

#[test]
fn every_command_is_allowed_and_nothing_else() {
    let capability: serde_json::Value =
        serde_json::from_str(include_str!("../capabilities/main.json")).unwrap();
    let permissions = capability["permissions"].as_array().unwrap().iter().map(|p| p.as_str().unwrap());
    let (events, commands): (Vec<_>, Vec<_>) = permissions.partition(|name| name.starts_with("core:"));
    assert_eq!(events, ["core:event:allow-listen", "core:event:allow-unlisten"]);
    let allowed: Vec<_> = commands
        .iter()
        .map(|name| name.strip_prefix("allow-").unwrap_or_else(|| panic!("{name}")).replace('-', "_"))
        .collect();
    assert_eq!(names(allowed.iter().map(String::as_str)), bindings());
}
