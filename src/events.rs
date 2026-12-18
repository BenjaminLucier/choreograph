//! What happens on the board, told to whoever is watching: the operator console (`web.rs`).
//!
//! The tools publish an [`Event`] after the transaction that caused it has committed, so a
//! watcher never hears of something that was rolled back. Publishing never waits and never fails:
//! with nobody watching, the event is dropped. A watcher that falls too far behind is told so by
//! the channel and starts again from a fresh snapshot, so nothing here grows without bound.
//!
//! No event carries a token; the types hold none.

use jiff::Timestamp;
use serde::Serialize;
use tokio::sync::broadcast;

use crate::message::Message;

/// How many events a slow watcher may fall behind by before it has to start again.
const CAPACITY: usize = 256;

/// One thing that happened, as the console receives it: JSON with a `type` and camelCase fields.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
// `Event` is a DOM type; the console's is its own name.
#[cfg_attr(test, ts(rename = "BoardEvent"))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Event {
    /// A member made a request, or changed its name.
    Member {
        id: String,
        name: Option<String>,
        authority: bool,
        #[cfg_attr(test, ts(type = "string | null"))]
        last_seen: Option<Timestamp>,
    },
    /// A member replaced its status.
    Status { id: String, status: Vec<String> },
    /// A message was sent: public or private, a root or a reply.
    Message(Message),
    /// A member acknowledged messages.
    Acknowledged {
        id: String,
        ids: Vec<String>,
        emoji: Option<String>,
    },
}

/// Where events are published and watchers listen. Cheap to share.
pub(crate) struct Events {
    sender: broadcast::Sender<Event>,
}

impl Events {
    pub(crate) fn new() -> Self {
        Self {
            sender: broadcast::channel(CAPACITY).0,
        }
    }

    /// Tells every watcher; nothing happens when there are none.
    pub(crate) fn publish(&self, event: Event) {
        let _ = self.sender.send(event);
    }

    /// Whether anyone is watching, so a caller can skip work only a watcher needs.
    pub(crate) fn watched(&self) -> bool {
        self.sender.receiver_count() > 0
    }

    /// A new watcher, hearing what is published from now on.
    #[cfg(feature = "web")]
    pub(crate) fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.sender.subscribe()
    }
}

#[cfg(all(test, feature = "web"))]
mod tests {
    use super::{Event, Events};

    fn status(id: &str) -> Event {
        Event::Status {
            id: id.to_owned(),
            status: vec!["editing".to_owned()],
        }
    }

    #[test]
    fn publishing_with_no_watcher_is_fine_and_a_watcher_hears_what_comes_after() {
        let events = Events::new();
        assert!(!events.watched());
        events.publish(status("m_aaaaaa"));
        let mut watcher = events.subscribe();
        assert!(events.watched());
        events.publish(status("m_bbbbbb"));
        let heard = watcher.try_recv().unwrap();
        assert!(matches!(heard, Event::Status { id, .. } if id == "m_bbbbbb"));
        assert!(watcher.try_recv().is_err());
    }

    #[test]
    fn an_event_is_json_with_a_type_and_camel_case_fields() {
        let event = Event::Acknowledged {
            id: "m_aaaaaa".to_owned(),
            ids: vec!["msg_x".to_owned()],
            emoji: Some("👀".to_owned()),
        };
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["type"], "acknowledged");
        assert_eq!(json["ids"][0], "msg_x");
        let member = Event::Member {
            id: "m_aaaaaa".to_owned(),
            name: None,
            authority: false,
            last_seen: None,
        };
        let json = serde_json::to_value(&member).unwrap();
        assert_eq!(json["type"], "member");
        assert!(json.get("lastSeen").is_some());
    }
}
