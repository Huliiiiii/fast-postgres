use std::future::Future;
use std::num::NonZeroUsize;
use std::ops::Deref;
use std::sync::{Arc, Mutex, Weak};

use asyncband::semaphore::{OwnedSemaphorePermit, Semaphore};
use futures_util::future::BoxFuture;

use crate::client::{Client, Transaction};
#[cfg(feature = "smol")]
use crate::connect::Config;
use crate::connect::ConnectError;
use crate::error::RequestError;

type Connector = dyn Fn() -> BoxFuture<'static, Result<Client, ConnectError>> + Send + Sync;

struct PoolInner {
    connect: Box<Connector>,
    idle: Mutex<Vec<Client>>,
    available: Arc<Semaphore>,
}

/// A connection that occupies a pool slot.
struct PoolConnection {
    client: Client,
    permit: OwnedSemaphorePermit,
}

/// An exclusive lease on a connection from a [`Pool`].
pub struct Lease {
    checked_out: Option<PoolConnection>,
    pool: Weak<PoolInner>,
}

impl Lease {
    /// Begins a transaction on the leased connection.
    pub fn transaction(&mut self) -> impl Future<Output = Result<Transaction<'_>, RequestError>> {
        self.checked_out
            .as_mut()
            .expect("lease owns a connection")
            .client
            .transaction()
    }
}

impl Deref for Lease {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self
            .checked_out
            .as_ref()
            .expect("lease owns a connection")
            .client
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let PoolConnection { client, permit } =
            self.checked_out.take().expect("lease owns a connection");
        let pool = self.pool.clone();
        client.reset(move |client| {
            if !client.is_closed()
                && let Some(pool) = pool.upgrade()
            {
                // Release the slot only after the connection is available for reuse,
                // otherwise a waiting acquisition may establish a new connection.
                pool.idle
                    .lock()
                    .expect("pool idle list poisoned")
                    .push(client);
                drop(permit);
            }
        });
    }
}

/// A bounded pool of PostgreSQL connections.
pub struct Pool {
    inner: Arc<PoolInner>,
}

impl Pool {
    /// Creates an empty pool with the given connector.
    ///
    /// The connector must be responsible for driving each connection for its entire lifetime.
    pub fn with_connector<Connector>(
        max_connections: NonZeroUsize,
        connector: impl Fn() -> Connector + Send + Sync + 'static,
    ) -> Self
    where
        Connector: Future<Output = Result<Client, ConnectError>> + Send + 'static,
    {
        Self {
            inner: Arc::new(PoolInner {
                connect: Box::new(move || Box::pin(connector())),
                idle: Mutex::new(Vec::new()),
                available: Arc::new(Semaphore::new(max_connections.get())),
            }),
        }
    }

    /// Creates an empty pool with the given connection limit.
    #[cfg(feature = "smol")]
    pub fn new(config: Config, max_connections: NonZeroUsize) -> Self {
        Self::with_connector(max_connections, move || {
            let config = config.clone();
            async move { config.connect_smol().await }
        })
    }

    /// Acquires a connection from the pool, waiting for an available slot if needed.
    ///
    /// Reuses an idle connection if one is available and open,
    /// otherwise establishes a new connection.
    pub fn acquire(&self) -> impl Future<Output = Result<Lease, ConnectError>> {
        let inner = &self.inner;
        async move {
            let permit = Arc::clone(&inner.available).acquire_owned(1).await;

            let idle_connection = {
                let mut idle = inner.idle.lock().expect("pool idle list poisoned");
                loop {
                    match idle.pop() {
                        Some(client) if client.is_closed() => {}
                        connection => break connection,
                    }
                }
            };
            let client = match idle_connection {
                Some(client) => client,
                None => (inner.connect)().await?,
            };

            Ok(Lease {
                checked_out: Some(PoolConnection { client, permit }),
                pool: Arc::downgrade(inner),
            })
        }
    }
}
