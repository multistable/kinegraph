// SPDX-License-Identifier: Apache-2.0
//! Where a document is, and one request for it and its bounded reply. The rest of the exchange, the connection's making and its verifying among it, is held by the library's twin tests, as the row's hub says.

#[cfg(test)]
mod giving;
#[cfg(test)]
mod got;
#[cfg(test)]
mod places;
