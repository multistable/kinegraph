// SPDX-License-Identifier: Apache-2.0
//! The kind of an error that the system gave, as a word (security §4): one of a closed set, and never the system's own text, which may quote what it was given, nor its number, which differs from one system to another.

use std::io::{self, ErrorKind};

/// The kinds that a word names, each with its word, in lower case with underscores as a reason is written: every other kind is [`OTHER`].
pub const KINDS: [(ErrorKind, &str); 27] = [
    (ErrorKind::NotFound, "not_found"),
    (ErrorKind::PermissionDenied, "permission_denied"),
    (ErrorKind::ConnectionRefused, "connection_refused"),
    (ErrorKind::ConnectionReset, "connection_reset"),
    (ErrorKind::ConnectionAborted, "connection_aborted"),
    (ErrorKind::NotConnected, "not_connected"),
    (ErrorKind::HostUnreachable, "host_unreachable"),
    (ErrorKind::NetworkUnreachable, "network_unreachable"),
    (ErrorKind::NetworkDown, "network_down"),
    (ErrorKind::AddrInUse, "address_in_use"),
    (ErrorKind::AddrNotAvailable, "address_not_available"),
    (ErrorKind::BrokenPipe, "broken_pipe"),
    (ErrorKind::AlreadyExists, "already_exists"),
    (ErrorKind::WouldBlock, "would_block"),
    (ErrorKind::NotADirectory, "not_a_folder"),
    (ErrorKind::IsADirectory, "a_folder"),
    (ErrorKind::DirectoryNotEmpty, "folder_not_empty"),
    (ErrorKind::ReadOnlyFilesystem, "read_only"),
    (ErrorKind::StorageFull, "storage_full"),
    (ErrorKind::InvalidInput, "invalid_input"),
    (ErrorKind::InvalidData, "invalid_data"),
    (ErrorKind::TimedOut, "timed_out"),
    (ErrorKind::WriteZero, "write_zero"),
    (ErrorKind::Interrupted, "interrupted"),
    (ErrorKind::Unsupported, "unsupported"),
    (ErrorKind::UnexpectedEof, "unexpected_end"),
    (ErrorKind::OutOfMemory, "out_of_memory"),
];

/// The word of a kind that [`KINDS`] does not name.
pub const OTHER: &str = "other";

/// Returns the word of the kind of `error`: its word in [`KINDS`], or [`OTHER`].
#[must_use]
pub fn kind_of(error: &io::Error) -> &'static str {
    let kind = error.kind();
    (KINDS.iter())
        .find_map(|(named, word)| (*named == kind).then_some(*word))
        .unwrap_or(OTHER)
}
