use crate::error::{Result, SudoBotError};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type UpdateHandler = Arc<dyn Fn(Update) -> BoxFuture<'static, Result<()>> + Send + Sync>;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub update_id: i64,
    #[serde(default)]
    pub message: Option<Message>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub message_id: String,
    pub date: i64,
    pub chat: Chat,
    #[serde(default)]
    pub from: Option<User>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Chat {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    #[serde(default)]
    pub is_bot: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BotCommand {
    pub name: String,
    pub description: String,
}

#[derive(Clone)]
pub struct Bot {
    token: String,
    api_base_url: String,
    client: Client,
    handlers: Vec<UpdateHandler>,
    commands: HashMap<String, UpdateHandler>,
    running: Arc<AtomicBool>,
}

impl Bot {
    pub fn new(token: impl Into<String>, api_base_url: impl Into<String>) -> Result<Self> {
        let token = token.into();
        if !token.starts_with("sbot_") {
            return Err(SudoBotError::InvalidToken);
        }
        let mut base = api_base_url.into().trim_end_matches('/').to_string();
        if !base.ends_with("/v1/sudo/bots") {
            base = format!("{base}/v1/sudo/bots");
        }
        let client = Client::builder()
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_keepalive(Duration::from_secs(30))
            .timeout(Duration::from_secs(60))
            .user_agent("sudo-bot-sdk-rust/0.1.1")
            .build()?;
        Ok(Self {
            token,
            api_base_url: base,
            client,
            handlers: Vec::new(),
            commands: HashMap::new(),
            running: Arc::new(AtomicBool::new(false)),
        })
    }

    /// HTTP client clone without handlers — safe for concurrent `send_message` from handlers.
    pub fn client_handle(&self) -> Bot {
        Self {
            token: self.token.clone(),
            api_base_url: self.api_base_url.clone(),
            client: self.client.clone(),
            handlers: Vec::new(),
            commands: HashMap::new(),
            running: Arc::clone(&self.running),
        }
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn on_message<F, Fut>(&mut self, handler: F)
    where
        F: Fn(Update) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        self.handlers.push(Arc::new(move |u| Box::pin(handler(u))));
    }

    pub fn on_command<F, Fut>(&mut self, name: &str, handler: F)
    where
        F: Fn(Update) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let key = name.trim_start_matches('/').to_ascii_lowercase();
        self.commands
            .insert(key, Arc::new(move |u| Box::pin(handler(u))));
    }

    pub async fn get_me(&self) -> Result<Value> {
        self.request("GET", "/me", None, None).await
    }

    pub async fn send_message(&self, chat_id: &str, text: &str) -> Result<Value> {
        self.send_message_with(chat_id, text, None, None).await
    }

    pub async fn send_message_with(
        &self,
        chat_id: &str,
        text: &str,
        parse_mode: Option<&str>,
        idempotency_key: Option<&str>,
    ) -> Result<Value> {
        let key = idempotency_key
            .map(str::to_string)
            .unwrap_or_else(|| Uuid::new_v4().to_string().replace('-', ""));
        let mut body = json!({ "chatId": chat_id, "text": text });
        if let Some(mode) = parse_mode {
            body["parseMode"] = json!(mode);
        }
        self.request("POST", "/me/sendMessage", Some(body), Some(key))
            .await
    }

    pub async fn get_updates(&self, offset: i64, limit: i64, timeout: i64) -> Result<Vec<Update>> {
        let path = format!("/me/getUpdates?offset={offset}&limit={limit}&timeout={timeout}");
        let value = self.request("GET", &path, None, None).await?;
        let result = value
            .get("result")
            .cloned()
            .unwrap_or_else(|| Value::Array(vec![]));
        Ok(serde_json::from_value(result)?)
    }

    pub async fn set_webhook(&self, url: &str, secret_token: Option<&str>) -> Result<Value> {
        let mut body = json!({ "url": url });
        if let Some(secret) = secret_token {
            body["secretToken"] = json!(secret);
        }
        self.request("POST", "/me/setWebhook", Some(body), None).await
    }

    pub async fn delete_webhook(&self) -> Result<Value> {
        self.request("POST", "/me/deleteWebhook", Some(json!({})), None)
            .await
    }

    pub async fn get_webhook_info(&self) -> Result<Value> {
        self.request("GET", "/me/getWebhookInfo", None, None).await
    }

    pub async fn set_my_commands(&self, commands: &[BotCommand]) -> Result<Value> {
        self.request(
            "POST",
            "/me/setMyCommands",
            Some(json!({ "commands": commands })),
            None,
        )
        .await
    }

    pub async fn get_my_commands(&self) -> Result<Vec<BotCommand>> {
        let value = self.request("GET", "/me/getMyCommands", None, None).await?;
        let commands = value
            .get("commands")
            .cloned()
            .unwrap_or_else(|| Value::Array(vec![]));
        Ok(serde_json::from_value(commands)?)
    }

    pub async fn process_update(&self, update: Update) -> Result<()> {
        if let Some(text) = update
            .message
            .as_ref()
            .and_then(|m| m.text.as_deref())
            .map(str::trim)
        {
            if let Some(rest) = text.strip_prefix('/') {
                let cmd = rest
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .split('@')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if let Some(handler) = self.commands.get(&cmd) {
                    return handler(update).await;
                }
            }
        }
        for handler in &self.handlers {
            handler(update.clone()).await?;
        }
        Ok(())
    }

    pub async fn start_polling(&self, timeout: i64) -> Result<()> {
        self.start_polling_opts(timeout, false).await
    }

    pub async fn start_polling_opts(&self, timeout: i64, drop_pending: bool) -> Result<()> {
        self.running.store(true, Ordering::SeqCst);
        let mut offset = 0_i64;
        if drop_pending {
            let pending = self.get_updates(0, 100, 0).await?;
            if let Some(last) = pending.last() {
                offset = last.update_id + 1;
            }
        }
        let mut backoff = 0.5_f64;
        while self.running.load(Ordering::SeqCst) {
            match self.get_updates(offset, 100, timeout).await {
                Ok(updates) => {
                    backoff = 0.5;
                    for update in updates {
                        let next = update.update_id + 1;
                        self.process_update(update).await?;
                        offset = offset.max(next);
                    }
                }
                Err(err) => {
                    eprintln!("[sudo-bot-sdk] poll error: {err}");
                    tokio::time::sleep(Duration::from_secs_f64(backoff)).await;
                    backoff = (backoff * 2.0).min(30.0);
                }
            }
        }
        Ok(())
    }

    async fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        idempotency_key: Option<String>,
    ) -> Result<Value> {
        let url = format!("{}{path}", self.api_base_url);
        let mut req = match method {
            "GET" => self.client.get(&url),
            "POST" => self.client.post(&url),
            _ => self.client.request(method.parse().unwrap(), &url),
        };
        req = req.bearer_auth(&self.token);
        if let Some(key) = idempotency_key {
            req = req.header("Idempotency-Key", key);
        }
        if let Some(body) = body {
            req = req.json(&body);
        }
        let response = req.send().await?;
        let status = response.status().as_u16();
        let value: Value = response.json().await.unwrap_or_else(|_| json!({}));
        if status >= 400 {
            let error = value
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            return Err(SudoBotError::Api { status, error });
        }
        Ok(value)
    }
}
