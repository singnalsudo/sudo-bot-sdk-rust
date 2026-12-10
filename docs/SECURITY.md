# Security

- Treat `sbot_` tokens as passwords. Rotate via BotFather or the owner token rotate API if leaked.
- Prefer HTTPS webhooks with a `secretToken` and verify `X-Sudo-Bot-Signature`.
- Point the SDK only at chat hosts you control or trust.
- Do not put tokens in URLs, client-side web apps, or public logs.
