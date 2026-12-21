// SPDX-License-Identifier: Apache-2.0
//! The checks of the canonical form: RFC 8785's own samples, how numbers, texts and the order of keys are written, that a canonical form read back is written the same, and that a list's form is made of its items' forms.

#[cfg(test)]
mod numbers;
#[cfg(test)]
mod order;
#[cfg(test)]
mod parts;
#[cfg(test)]
mod round_trip;
#[cfg(test)]
mod samples;
#[cfg(test)]
mod texts;
#[cfg(test)]
mod written;
