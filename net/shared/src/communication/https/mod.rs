//! The devices' transport: HTTP polling against the queue (`netserver`), the only transport
//! the fleet runs. A device polls `GET /tasks/poll`, reports `POST /tasks/{id}/complete` or
//! `/fail`, and sends its own state straight to the state service (`state.rs`).
//!
//! The server half (`HttpsServerCommunication`) and the NATS / ThinNats transports were
//! deleted with the routes and orchestrator they served: nothing in the running fleet
//! reached them.

pub mod client;
mod poll;
mod state;

pub use client::*;
