use sudo_bot_sdk::Bot;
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
