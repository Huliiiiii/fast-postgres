mod blocking;
mod client;
mod connect;
mod driver;
pub mod error;
pub mod params;
mod pool;
mod row_types;
#[cfg(feature = "simd-utf8")]
mod simd_text;
mod wire;

pub use blocking::{BlockingClient, BlockingQuery};
pub use client::{
    Client, PrepareError, Query, QueryError, Rows, Statement, Transaction, TransactionError,
    TypedRows,
};
#[cfg(any(feature = "smol", feature = "tokio"))]
pub use connect::{Config, Endpoint, Tls};
pub use connect::{ConnectError, StartupConfig};
pub use driver::Driver;
pub use pool::{Lease, Pool};
pub use postgres_types;
pub use row_types::RowTypes;
#[cfg(feature = "simd-utf8")]
pub use simd_text::SimdText;
pub use wire::{ColumnMeta, DecodeError, DecodeErrorKind, Row};
