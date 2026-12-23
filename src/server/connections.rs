//! The server's sets of open connections, each bounded by
//! [`CONNECTION_LIMIT`].

use std::collections::BTreeMap;
use std::net::{Shutdown, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use super::CONNECTION_LIMIT;
use crate::lock::lock;

/// The open connections, at most [`CONNECTION_LIMIT`], each with a handle
/// that closes it when the server stops.
#[derive(Debug, Default)]
pub(super) struct Connections {
    open: Mutex<BTreeMap<u64, TcpStream>>,
    next: AtomicU64,
}

impl Connections {
    /// Takes `connection` when fewer than [`CONNECTION_LIMIT`] are open, and
    /// returns its slot, which frees the place when it is dropped.
    pub(super) fn admit(&self, connection: &TcpStream) -> Option<Slot<'_>> {
        let handle = connection.try_clone().ok()?;
        let mut open = lock(&self.open);
        if open.len() >= CONNECTION_LIMIT {
            return None;
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        open.insert(id, handle);
        Some(Slot {
            connections: self,
            id,
        })
    }

    /// Closes the reading side of every open connection, so a thread that
    /// waits for a request or its body ends at once. A thread that writes
    /// its reply, such as the last lines of a stream, ends by its write
    /// deadline.
    pub(super) fn close_reads(&self) {
        for connection in lock(&self.open).values() {
            // A connection that the client has closed refuses the shutdown.
            connection.shutdown(Shutdown::Read).ok();
        }
    }
}

/// The place of one open connection.
#[derive(Debug)]
pub(super) struct Slot<'a> {
    connections: &'a Connections,
    id: u64,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        lock(&self.connections.open).remove(&self.id);
    }
}
