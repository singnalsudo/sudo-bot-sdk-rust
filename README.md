# sudo-bot-sdk (Rust)

Official Rust SDK for the **Sudo Messenger Bot API**.

## Install

```toml
[dependencies]
sudo-bot-sdk = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## Quickstart

```rust
use sudo_bot_sdk::{Bot, Result};

#[tokio::main]
async fn main() -> Result<()> {
    let mut bot = Bot::new(
        std::env::var("SUDO_BOT_TOKEN")?,
        std::env::var("SUDO_BOTS_URL")?,
    )?;

    let bot_ref = bot.clone();
    bot.on_message(move |update| {
        let bot = bot_ref.clone();
        async move {
            if let Some(msg) = update.message {
                if let Some(text) = msg.text {
                    bot.send_message(&msg.chat.id, &text).await?;
                }
            }
            Ok(())
        }
    });

    bot.start_polling(25).await
}
```

TLS keep-alive is enabled by default for low-latency long-poll loops.

Also available: `verify_webhook_signature`, `stop()`, `start_polling_opts(..., drop_pending)`,
`send_message_with(..., parse_mode, idempotency_key)`, and `client_handle()` for send-from-handlers.

## License

MIT
