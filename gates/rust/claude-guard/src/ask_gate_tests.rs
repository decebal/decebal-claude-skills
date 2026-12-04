//! What counts as a question typed into the reply, and what does not.

use super::{inline_question, reason};

#[test]
fn a_question_or_a_handed_over_decision_is_caught() {
    for text in [
        "Done.\n\n1. **Keep the ownership proof on every read?** At 400 runs it costs 37 ms.",
        "Should I push now",
        "Want me to open the PR",
        "Which one do you want: A or B?",
        "Pushed. Let me know if the copy reads right.",
        "**Decisions and actions for you:**",
        "Merge first (your call).",
        "Ready to go?)",
        "- Option A or option B?",
    ] {
        assert!(inline_question(text).is_some(), "missed: {text}");
    }
}

#[test]
fn statements_code_and_quotes_are_not() {
    for text in [
        "Pushed f47bbd0. 15 tests pass.",
        "Fetched https://example.com/a?b=1&c=2 and read it.",
        "The guard matches `if x? { }` in Rust.",
        "```\nwhat is this?\n```\nDone.",
        "> Why the hook?\n\nHook added.",
        "- It catches phrases such as \"want me to\", \"your call\", \"let me know\".",
        "The prompt read \"Ship it?\" and nothing else.",
        "Asked with AskUserQuestion. You picked keep.",
        "",
    ] {
        assert!(inline_question(text).is_none(), "false positive: {text}");
    }
}

#[test]
fn the_reason_points_at_ask_user_question_with_a_recommendation() {
    let r = reason("Ship it?");
    assert!(r.contains("AskUserQuestion") && r.contains("(Recommended)"));
    assert!(r.contains("Ship it?"));
}
