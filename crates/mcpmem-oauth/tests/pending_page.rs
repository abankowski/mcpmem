use mcpmem_oauth::consent::{page, pending_page};

#[test]
fn waiting_and_consent_share_the_theme_and_escape_identity() {
    let waiting = pending_page("<user>{{ticket}}", "browser-ticket");
    let consent = page(
        "Claude",
        "User",
        "https://example.org/cb",
        &[],
        "csrf",
        "state",
    );
    let style = |html: &str| {
        html.split_once("<style>")
            .unwrap()
            .1
            .split_once("</style>")
            .unwrap()
            .0
            .to_owned()
    };
    assert!(style(&waiting).contains("--surface-0"));
    assert_eq!(style(&waiting), style(&consent));
    assert!(waiting.contains("&lt;user&gt;{{ticket}}"));
    assert!(waiting.contains("action=\"continue\""));
    assert!(waiting.contains("value=\"browser-ticket\""));
    assert!(waiting.contains("disabled>Continue"));
}
