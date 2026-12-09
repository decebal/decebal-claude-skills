use crate::args::parse;

fn argv(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn reads_values_switches_and_comma_lists() {
    let (command, args) = parse(&argv(&[
        "triage",
        "--repo",
        "o/r",
        "--author=a,b",
        "--author",
        "c",
        "--no-fetch",
    ]))
    .unwrap();
    assert_eq!(command, "triage");
    assert_eq!(args.value("repo").as_deref(), Some("o/r"));
    assert_eq!(args.list("author"), ["a", "b", "c"]);
    assert!(args.flag("no-fetch"));
    assert_eq!(args.number("limit", 100_u32).unwrap(), 100);
}

#[test]
fn config_may_precede_the_command() {
    let (command, args) = parse(&argv(&["--config", "x.toml", "render"])).unwrap();
    assert_eq!(command, "render");
    assert_eq!(args.value("config").as_deref(), Some("x.toml"));
}

#[test]
fn refuses_what_it_does_not_know() {
    assert!(parse(&argv(&["deploy"])).is_err());
    assert!(parse(&argv(&["render", "--repo", "o/r"])).is_err());
    assert!(parse(&argv(&["triage", "--repo"])).is_err());
    assert!(parse(&argv(&["triage", "--no-fetch=yes"])).is_err());
    assert!(parse(&argv(&[])).is_err());
}

#[test]
fn a_bad_number_is_an_error() {
    let (_, args) = parse(&argv(&["triage", "--limit", "many"])).unwrap();
    assert!(args.number("limit", 100_u32).is_err());
}
