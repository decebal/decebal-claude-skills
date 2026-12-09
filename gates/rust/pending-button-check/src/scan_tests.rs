use crate::scan::{scan_source, Violation};

fn flags(src: &str) -> Vec<String> {
    scan_source(src).into_iter().map(|v| v.flag).collect()
}

#[test]
fn flags_a_relabel_that_only_disables() {
    let src =
        "<Button onclick={save} disabled={saving}>\n  {saving ? \"Saving…\" : \"Save\"}\n</Button>";
    assert_eq!(
        scan_source(src),
        vec![Violation {
            line: 1,
            flag: "saving".into()
        }]
    );
}

#[test]
fn flags_an_if_block_label_and_reports_its_line() {
    let src = "<p>x</p>\n<Button\n  disabled={busy}\n>{#if busy}Working{:else}Go{/if}</Button>";
    assert_eq!(
        scan_source(src),
        vec![Violation {
            line: 2,
            flag: "busy".into()
        }]
    );
}

#[test]
fn flags_a_text_link_relabel_that_only_disables() {
    let src = "<TextLink disabled={saving}>{saving ? \"Saving…\" : \"Save\"}</TextLink>";
    assert_eq!(flags(src), vec!["saving"]);
}

#[test]
fn finds_the_flag_among_other_disabled_conditions() {
    let src = "<Button disabled={!name.trim() || (a ? b : c) || creating}>{creating ? \"Creating…\" : \"Create\"}</Button>";
    assert_eq!(flags(src), vec!["creating"]);
}

#[test]
fn accepts_a_button_that_passes_loading() {
    let with_attr =
        "<Button loading={saving} disabled={!dirty}>{saving ? \"Saving…\" : \"Save\"}</Button>";
    let shorthand =
        "<Button {loading}\n  disabled={!ready || loading}>{loading ? \"…\" : \"Go\"}</Button>";
    assert!(scan_source(with_attr).is_empty());
    assert!(scan_source(shorthand).is_empty());
}

#[test]
fn ignores_a_disabled_flag_the_label_does_not_switch_on() {
    let src = "<Button disabled={busy} onclick={() => (open = false)}>Cancel</Button>";
    assert!(scan_source(src).is_empty());
}

#[test]
fn does_not_read_another_component_named_like_a_button() {
    let src = "<ButtonGroup disabled={busy}>{busy ? \"a\" : \"b\"}</ButtonGroup>";
    assert!(scan_source(src).is_empty());
}

#[test]
fn does_not_mistake_a_loading_prefix_for_the_loading_prop() {
    let src =
        "<Button disabled={pending} data-loading={pending}>{pending ? \"…\" : \"Go\"}</Button>";
    assert_eq!(flags(src), vec!["pending"]);
}
