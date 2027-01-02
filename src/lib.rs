pub mod blocking;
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

pub use client::{
    Client, PrepareError, Query, QueryError, RowDecoder, Rows, Statement, Transaction,
    TransactionError, TypedQuery, TypedRows,
};
#[cfg(all(any(async_runtime, feature = "blocking"), feature = "tls"))]
pub use connect::{ChannelBinding, Tls};
#[cfg(any(async_runtime, feature = "blocking"))]
pub use connect::{Config, Endpoint};
pub use connect::{ConnectError, StartupConfig};
pub use driver::Driver;
pub use error::{ExecuteError, RequestError, SubmitError};
pub use pool::{Lease, Pool};
pub use postgres_types;
pub use row_types::{DecodeRow, RowTypes};
#[cfg(feature = "simd-utf8")]
pub use simd_text::SimdText;
#[cfg(feature = "derive")]
pub use tinypg_derive::DecodeRow;
pub use wire::{ColumnMeta, DecodeError, DecodeErrorKind, Row};
