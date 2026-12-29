// SPDX-License-Identifier: Apache-2.0
//! What a worker written in Rust needs to serve the Temporal runner (worker §5).
//!
//! [`Told`] is what such a worker is told of Temporal, by its variables and by its code, judged where it starts; [`NotTold`] says why what it is told refuses the start.

mod told;

pub use told::{Named, NotTold, Of, Tls, Told};
