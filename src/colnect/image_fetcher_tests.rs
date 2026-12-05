use super::*;

#[test]
fn test_fetch_text_invalid_url_err() {
    let f = ReqwestFetcher::new();
    let res = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(fetch_text(f.client(), "http:::/::invalid-url"));
    assert!(res.is_err());
}

#[test]
fn test_fetch_bytes_invalid_url_err() {
    let f = ReqwestFetcher::new();
    let res = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(fetch_bytes(f.client(), "http:::/::invalid-url"));
    assert!(res.is_err());
}
