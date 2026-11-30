//! Opens an alert with an event, accepts and resolves it, lists users and
//! pings a heartbeat monitor.
//!
//! ```sh
//! ILERT_API_TOKEN=... ILERT_INTEGRATION_KEY=... cargo run --example quickstart
//! ```
//!
//! Environment:
//! - `ILERT_API_TOKEN`: an ilert API key (for alerts and users)
//! - `ILERT_INTEGRATION_KEY`: the integration key of an API alert source
//! - `ILERT_HEARTBEAT_KEY` (optional): the integration key of a heartbeat monitor
//! - `ILERT_API_HOST`, `ILERT_BEAT_HOST` (optional): other API and heartbeat hosts

use std::env;
use std::error::Error;
use std::time::Duration;

use ilert::ilert::ILert;
use ilert::ilert_builders::{
    AlertGetApiResource, AlertPutApiResource, EventApiResource, EventImage, EventLink,
    ILertEventType, ILertPriority, PingApiResource, UserGetApiResource,
};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let api_token = env::var("ILERT_API_TOKEN")?;
    let integration_key = env::var("ILERT_INTEGRATION_KEY")?;
    let api_host = env::var("ILERT_API_HOST").ok();
    let beat_host = env::var("ILERT_BEAT_HOST").ok();

    // Defaults: https://api.ilert.com, https://beat.ilert.com, 25 s timeout.
    let mut client = ILert::new_with_opts(
        api_host.as_deref(),
        beat_host.as_deref(),
        None,
        Some("quickstart/1.0"),
    )?;
    client.auth_via_token(&api_token)?;

    // Open an alert. Events with the same alert key belong to the same alert.
    let alert_key = format!("quickstart-{}", std::process::id());
    let result = client
        .create()
        .event(
            &integration_key,
            ILertEventType::ALERT,
            Some("Host srv/mail01 is CRITICAL".to_string()),
            Some(alert_key.clone()),
        )
        .execute()
        .await?;
    println!("alert event: {}", result.status);

    // Add details, an image, a link and custom fields to the same alert.
    let result = client
        .create()
        .event_with_details(
            &integration_key,
            ILertEventType::ALERT,
            Some("Host srv/mail01 is CRITICAL".to_string()),
            Some(alert_key.clone()),
            Some("Disk /var is 98% full".to_string()),
            Some(ILertPriority::LOW),
            Some(vec![EventImage::new("https://example.com/disk.png")]),
            Some(vec![EventLink::new("https://example.com/runbooks/disk")]),
            Some(json!({ "host": "srv/mail01", "disk": "/var" })),
            None, // routing key
            None, // severity
            None, // labels
            None, // services
        )
        .execute()
        .await?;
    println!("detailed event: {}", result.status);

    // Events are processed asynchronously: wait for the alert to appear.
    let mut alert_id = None;
    for _ in 0..20 {
        let alerts = client
            .get()
            .filter("states", "PENDING")
            .limit(100)
            .alerts()
            .execute()
            .await?;
        alert_id = alerts
            .body_json
            .as_ref()
            .and_then(|body| body.as_array())
            .and_then(|list| list.iter().find(|a| a["alertKey"] == alert_key.as_str()))
            .and_then(|alert| alert["id"].as_i64());
        if alert_id.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let alert_id = alert_id.ok_or("the alert did not appear")?;
    println!("alert id: {}", alert_id);

    // Accept and resolve the alert through the REST API.
    let result = client.update().accept_alert(alert_id).execute().await?;
    println!("accept: {}", result.status);
    let result = client.update().resolve_alert(alert_id).execute().await?;
    println!("resolve: {}", result.status);

    // A RESOLVE event with the same alert key resolves it as well.
    let result = client
        .create()
        .event(
            &integration_key,
            ILertEventType::RESOLVE,
            None,
            Some(alert_key),
        )
        .execute()
        .await?;
    println!("resolve event: {}", result.status);

    // List users, with paging and filters.
    let users = client
        .get()
        .skip(0)
        .limit(10)
        .filter("role", "RESPONDER")
        .users()
        .execute()
        .await?;
    println!("users: {}", users.status);

    // Ping a heartbeat monitor.
    if let Ok(heartbeat_key) = env::var("ILERT_HEARTBEAT_KEY") {
        let result = client.head().ping(&heartbeat_key).execute().await?;
        println!("heartbeat ping: {}", result.status);
    }

    Ok(())
}
