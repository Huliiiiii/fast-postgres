#![cfg(any(feature = "serde-json", feature = "time"))]

#[path = "../fixtures/blocking.rs"]
mod blocking;
#[path = "../fixtures/mod.rs"]
mod fixtures;

#[cfg(feature = "serde-json")]
mod json;
#[cfg(feature = "time")]
mod time;
