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
#[cfg(all(async_runtime, feature = "tls"))]
pub use connect::{ChannelBinding, Tls};
#[cfg(async_runtime)]
pub use connect::{Config, Endpoint};
pub use connect::{ConnectError, StartupConfig};
pub use driver::Driver;
pub use error::{ExecuteError, RequestError, SubmitError};
#[cfg(feature = "derive")]
pub use fast_postgres_derive::DecodeRow;
pub use pool::{Lease, Pool};
pub use postgres_types;
pub use row_types::{DecodeRow, RowTypes};
#[cfg(feature = "simd-utf8")]
pub use simd_text::SimdText;
pub use wire::{ColumnMeta, DecodeError, DecodeErrorKind, Row};
