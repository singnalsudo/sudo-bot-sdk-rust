use std::sync::Arc;
use sudo_bot_sdk::{Bot, Result};

#[tokio::main]
async fn main() -> Result<()> {
    let token = std::env::var("SUDO_BOT_TOKEN").expect("SUDO_BOT_TOKEN");
    let api = std::env::var("SUDO_BOTS_URL").unwrap_or_else(|_| "https://chat.sudo-i.xyz".into());
    let mut bot = Bot::new(token, api)?;
    let sender = Arc::new(bot.client_handle());

    let starter = Arc::clone(&sender);
    bot.on_command("start", move |update| {
        let bot = Arc::clone(&starter);
        async move {
            if let Some(msg) = update.message {
                bot.send_message(
                    &msg.chat.id,
                    "Hello from Sudo Bot SDK (Rust). Send any text to echo.",
                )
                .await?;
            }
            Ok(())
        }
    });

    let echo = Arc::clone(&sender);
    bot.on_message(move |update| {
        let bot = Arc::clone(&echo);
        async move {
            if let Some(msg) = update.message {
                if let Some(text) = msg.text {
                    if !text.starts_with('/') {
                        bot.send_message(&msg.chat.id, &text).await?;
                    }
                }
            }
            Ok(())
        }
    });

    let me = bot.get_me().await?;
    println!("running as {me}");
    bot.start_polling_opts(25, false).await
}
