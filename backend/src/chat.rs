//! Live chat delivery.
//!
//! Each community has an in-memory "radio channel" (a tokio broadcast channel).
//! When someone sends a message, we save it to the database and broadcast it;
//! everyone with that community's chat open receives it over their WebSocket.
//! Channels are created on first use and cost nothing when nobody is listening.
//!
//! This works on one server. If Mains ever runs on several servers, swap this for
//! Postgres LISTEN/NOTIFY or Redis pub/sub so messages reach all of them.

use std::{collections::HashMap, sync::Mutex};

use serde::Serialize;
use tokio::sync::broadcast;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize)]
pub struct ChatMessage {
    pub id: Uuid,
    pub community_slug: String,
    pub sender: crate::routes::posts::Author,
    pub body: String,
    pub created_at: String,
    /// True when a moderator removed this message: open chat windows drop it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

#[derive(Default)]
pub struct ChatHub {
    channels: Mutex<HashMap<Uuid, broadcast::Sender<ChatMessage>>>,
}

impl ChatHub {
    fn sender(&self, community_id: Uuid) -> broadcast::Sender<ChatMessage> {
        let mut channels = self.channels.lock().expect("chat hub lock");
        // Drop channels nobody listens to anymore, so memory doesn't grow forever.
        channels.retain(|_, tx| tx.receiver_count() > 0);
        channels.entry(community_id).or_insert_with(|| broadcast::channel(256).0).clone()
    }

    pub fn subscribe(&self, community_id: Uuid) -> broadcast::Receiver<ChatMessage> {
        self.sender(community_id).subscribe()
    }

    pub fn publish(&self, community_id: Uuid, msg: ChatMessage) {
        // An error only means nobody is listening right now; that's fine.
        let _ = self.sender(community_id).send(msg);
    }

    /// How many open chat windows this community has (shown as "N in chat").
    pub fn listeners(&self, community_id: Uuid) -> usize {
        self.channels
            .lock()
            .expect("chat hub lock")
            .get(&community_id)
            .map(|tx| tx.receiver_count())
            .unwrap_or(0)
    }
}
