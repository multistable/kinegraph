// SPDX-License-Identifier: Apache-2.0
//! The tests of the crate that names Postgres's library, over the database that `KINEGRAPH_TEST_POSTGRES_URL` names, each in a schema of its own, and over a listener of their own that stands where a database would be: encryption, the password's file, the pool and its guards, the version and the moves, what stands where a store would be, how a failure is sorted, how a call's statements are sent, how long a call may take, what a commit answers, and what each transaction sees.

#[cfg(test)]
mod encrypting;
#[cfg(test)]
mod leaving;
#[cfg(test)]
mod limits;
#[cfg(test)]
mod losing;
#[cfg(test)]
mod moving;
#[cfg(test)]
mod passwords;
#[cfg(test)]
mod place;
#[cfg(test)]
mod pooling;
#[cfg(test)]
mod relay;
#[cfg(test)]
mod settling;
#[cfg(test)]
mod sorting;
#[cfg(test)]
mod standing;
#[cfg(test)]
mod transactions;
