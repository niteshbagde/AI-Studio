use std::ffi::OsString;

use hub_browser::{BrowserEngine, BrowserError, DomainPolicy, ObscuraAdapter, MAX_WAIT_SECS};
use hub_core::CancellationToken;

fn adapter(policy: DomainPolicy) -> ObscuraAdapter {
    ObscuraAdapter::new("definitely-not-installed-obscura".into(), policy)
}

#[test]
fn builds_fetch_command_with_capped_wait() {
    let mut a = adapter(DomainPolicy::default());
    a.wait_secs = 7;
    let args = a.fetch_args("https://example.com/p?q=1").unwrap();
    let expected = ["fetch", "https://example.com/p?q=1", "--wait", "7"];
    assert_eq!(args, expected.map(OsString::from));
    a.wait_secs = 9999;
    let args = a.fetch_args("https://example.com").unwrap();
    assert_eq!(args[3], OsString::from(MAX_WAIT_SECS.to_string()));
}

#[test]
fn private_and_local_hosts_are_denied_by_default() {
    let policy = DomainPolicy::default();
    for url in [
        "http://localhost/",
        "http://LOCALHOST./",
        "http://api.localhost/",
        "http://printer.local/",
        "http://intranet/",
        "http://127.0.0.1/",
        "http://2130706433/",
        "http://0x7f.1/",
        "http://10.1.2.3/",
        "http://172.16.0.1/",
        "http://192.168.1.1/",
        "http://169.254.169.254/",
        "http://100.64.0.1/",
        "http://0.0.0.0/",
        "http://[::1]/",
        "http://[::ffff:127.0.0.1]/",
        "http://[64:ff9b::a00:1]/",
        "http://[2002:c0a8:101::]/",
        "http://[fd00::1]/",
        "http://[fe80::1]/",
        "http://user@127.0.0.1/",
        "file:///etc/passwd",
    ] {
        assert!(
            matches!(policy.check(url), Err(BrowserError::Blocked { .. })),
            "{url} was not blocked"
        );
    }
    for url in ["https://example.com", "http://8.8.8.8", "http://172.32.0.1", "http://[2606:4700::1111]"] {
        assert!(policy.check(url).is_ok(), "{url} was blocked");
    }
    assert!(matches!(policy.check("not a url"), Err(BrowserError::InvalidUrl { .. })));
    let open = DomainPolicy { allow_private: true, ..DomainPolicy::default() };
    assert!(open.check("http://127.0.0.1:8080").is_ok());
}

#[test]
fn allow_and_deny_lists_match_whole_labels() {
    let policy = DomainPolicy {
        allow: vec!["Example.com".into()],
        deny: vec!["ads.example.com".into()],
        allow_private: false,
    };
    assert!(policy.check("https://example.com").is_ok());
    assert!(policy.check("https://docs.example.com.").is_ok());
    assert!(policy.check("https://x.ads.example.com").is_err());
    assert!(policy.check("https://badexample.com").is_err());
    assert!(policy.check("https://example.com.evil.net").is_err());
}

#[tokio::test]
async fn missing_binary_gives_structured_error() {
    let err = adapter(DomainPolicy::default())
        .fetch("http://8.8.8.8/", &CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(err, BrowserError::BinaryMissing { .. }), "{err}");
}

#[tokio::test]
async fn cancelled_fetch_does_not_run() {
    let cancel = CancellationToken::new();
    cancel.cancel();
    let err = adapter(DomainPolicy::default())
        .fetch("http://8.8.8.8/", &cancel)
        .await
        .unwrap_err();
    assert!(matches!(err, BrowserError::Cancelled));
}
