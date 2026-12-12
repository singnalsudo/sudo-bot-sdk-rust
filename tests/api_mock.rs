use hmac::{Hmac, Mac};
use sha2::Sha256;
use sudo_bot_sdk::{verify_webhook_signature, Bot};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn get_me_ok() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sudo/bots/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "handle": "echo_bot",
            "deliveryReady": true
        })))
        .mount(&server)
        .await;

    let bot = Bot::new("sbot_testtokenvalue1234567890", server.uri()).unwrap();
    let me = bot.get_me().await.unwrap();
    assert_eq!(me["handle"], "echo_bot");
}

#[test]
fn webhook_signature_ok() {
    let secret = "0123456789abcdef";
    let body = br#"{"updateId":1}"#;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(body);
    let header = format!("sha256={}", hex::encode(mac.finalize().into_bytes()));
    assert!(verify_webhook_signature(secret, body, Some(&header)));
    assert!(!verify_webhook_signature(secret, body, Some("sha256=deadbeef")));
}
