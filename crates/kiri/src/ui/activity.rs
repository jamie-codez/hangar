//! The Activity Monitor's sample for the page: the daemon's snapshot of the
//! guest and its containers (`GET /hangar/activity`), sent as an `activity`
//! event. A failure goes as an `error` the view can say, not as a toast: the
//! monitor asks again every couple of seconds while it is open.

use serde_json::json;

use crate::client;

/// The sample as the page reads it: `{type, ok, sample | error}`.
pub fn event() -> String {
    match client::get("/hangar/activity") {
        Ok(sample) => json!({"type": "activity", "ok": true, "sample": sample}),
        Err(e) => json!({"type": "activity", "ok": false, "error": e.to_string()}),
    }
    .to_string()
}
