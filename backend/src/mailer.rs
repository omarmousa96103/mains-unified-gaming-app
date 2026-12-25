//! Sending emails (confirm your email, reset your password).
//!
//! With RESEND_API_KEY set, emails go out through Resend (free plan: 3,000 a month).
//! Without it, they're printed to the server log so the links can still be tested.

use serde_json::json;

pub struct Mailer {
    api_key: Option<String>,
    from: String,
    http: reqwest::Client,
}

pub struct Email {
    pub to: String,
    pub subject: String,
    pub text: String,
    pub html: String,
}

impl Mailer {
    pub fn new(api_key: Option<String>, from: String) -> Self {
        if api_key.is_none() {
            tracing::info!("RESEND_API_KEY not set: emails will be printed to this log instead of sent");
        }
        Self { api_key, from, http: reqwest::Client::new() }
    }

    pub async fn send(&self, email: Email) -> anyhow::Result<()> {
        let Some(key) = &self.api_key else {
            tracing::info!(to = %email.to, subject = %email.subject, "EMAIL (not sent, no RESEND_API_KEY):\n{}", email.text);
            return Ok(());
        };
        let res = self
            .http
            .post("https://api.resend.com/emails")
            .bearer_auth(key)
            .json(&json!({ "from": self.from, "to": [email.to], "subject": email.subject, "text": email.text, "html": email.html }))
            .send()
            .await?;
        anyhow::ensure!(res.status().is_success(), "Resend refused the email: {} {}", res.status(), res.text().await.unwrap_or_default());
        Ok(())
    }
}

/// A simple, readable email layout: one message and one button.
pub fn layout(heading: &str, paragraph: &str, button: &str, link: &str, footer: &str) -> (String, String) {
    let text = format!("{heading}\n\n{paragraph}\n\n{button}: {link}\n\n{footer}\n\n— Mains");
    let html = format!(
        r#"<div style="font-family:Inter,Segoe UI,Arial,sans-serif;max-width:480px;margin:0 auto;padding:24px;color:#15121f">
<p style="font-size:22px;font-weight:700;margin:0 0 16px">mains<span style="color:#6d4aff">.</span></p>
<h1 style="font-size:20px;margin:0 0 12px">{heading}</h1>
<p style="font-size:15px;line-height:1.5;margin:0 0 20px">{paragraph}</p>
<p><a href="{link}" style="display:inline-block;background:#6d4aff;color:#fff;text-decoration:none;font-weight:700;padding:12px 20px;border-radius:10px">{button}</a></p>
<p style="font-size:13px;color:#6b6580;line-height:1.5;margin-top:24px">{footer}<br>If the button doesn't work, copy this link: {link}</p>
</div>"#
    );
    (text, html)
}
