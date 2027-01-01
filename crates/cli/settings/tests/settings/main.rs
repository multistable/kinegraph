// SPDX-License-Identifier: Apache-2.0
//! A server's settings against `docs/spec/settings.md` and principals §6: the layers, the strict file, what each setting takes, the identity providers, the listed credentials, the store, the settings of a `postgres` store, the runner, what a worker is told of it, and the rules that rest on more than one setting.

#[cfg(test)]
mod credentials;
#[cfg(test)]
mod file;
#[cfg(test)]
mod given;
#[cfg(test)]
mod identity_providers;
#[cfg(test)]
mod in_project;
#[cfg(test)]
mod layers;
#[cfg(test)]
mod postgres;
#[cfg(test)]
mod postgres_rules;
#[cfg(test)]
mod rules;
#[cfg(test)]
mod runner;
#[cfg(test)]
mod runner_rules;
#[cfg(test)]
mod store;
#[cfg(test)]
#[path = "../../../../formats/access/tests/access/tables.rs"]
mod tables;
#[cfg(test)]
mod telling;
#[cfg(test)]
mod values;
