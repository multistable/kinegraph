// SPDX-License-Identifier: Apache-2.0
//! A predicate: tests of subjects, joined by `and`, `or` and `not`, held to its depth as it
//! is built.

use serde_json::Value;

use crate::refusal::{Bounds, Refusal};
use crate::test::Test;

/// A predicate over subjects of the type `S`, which the caller chooses and reads. It is
/// never deeper than the [`Bounds`] that it was built with: a test of a subject is 1, and
/// what joins others is one deeper than the deepest of them, so one deeper would be
/// refused as it is built. Two predicates are equal where they are built alike, of equal
/// subjects and equal tests in the same places.
#[derive(Debug, Clone, PartialEq)]
pub struct Predicate<S> {
    /// What it is.
    form: Form<S>,
    /// How deep it is.
    depth: usize,
}

/// What a predicate is.
#[derive(Debug, Clone, PartialEq)]
enum Form<S> {
    /// Each of these holds.
    And(Vec<Predicate<S>>),
    /// At least one of these holds.
    Or(Vec<Predicate<S>>),
    /// This does not hold.
    Not(Box<Predicate<S>>),
    /// The test holds of the subject.
    Test {
        /// What is tested.
        subject: S,
        /// How.
        test: Test,
    },
}

impl<S> Predicate<S> {
    /// Returns the predicate that `test` holds of `subject`, which is 1 deep.
    #[must_use]
    pub fn test(subject: S, test: Test) -> Self {
        Self {
            form: Form::Test { subject, test },
            depth: 1,
        }
    }

    /// Returns the predicate that each of `conditions` holds, which holds where there are
    /// none.
    ///
    /// # Errors
    ///
    /// Returns [`Refusal::Deep`] where it would be deeper than `bounds` allow.
    pub fn and(conditions: Vec<Self>, bounds: Bounds) -> Result<Self, Refusal> {
        let deepest = conditions.iter().map(|condition| condition.depth).max();
        Self::joining(deepest, Form::And(conditions), bounds)
    }

    /// Returns the predicate that at least one of `conditions` holds, which does not hold
    /// where there are none.
    ///
    /// # Errors
    ///
    /// Returns [`Refusal::Deep`] where it would be deeper than `bounds` allow.
    pub fn or(conditions: Vec<Self>, bounds: Bounds) -> Result<Self, Refusal> {
        let deepest = conditions.iter().map(|condition| condition.depth).max();
        Self::joining(deepest, Form::Or(conditions), bounds)
    }

    /// Returns the predicate that `condition` does not hold.
    ///
    /// # Errors
    ///
    /// Returns [`Refusal::Deep`] where it would be deeper than `bounds` allow.
    pub fn not(condition: Self, bounds: Bounds) -> Result<Self, Refusal> {
        let deepest = Some(condition.depth);
        Self::joining(deepest, Form::Not(Box::new(condition)), bounds)
    }

    /// Returns `form`, one deeper than `deepest`, what it joins, or the refusal where that
    /// is deeper than `bounds` allow.
    fn joining(deepest: Option<usize>, form: Form<S>, bounds: Bounds) -> Result<Self, Refusal> {
        let depth = 1 + deepest.unwrap_or(0);
        if depth > bounds.depth {
            return Err(Refusal::Deep);
        }
        Ok(Self { form, depth })
    }

    /// Returns the subjects that the predicate tests, in the order that they are written.
    #[must_use]
    pub fn subjects(&self) -> Vec<&S> {
        let mut subjects = Vec::new();
        self.gather(&mut subjects);
        subjects
    }

    /// Puts the subjects of the predicate in `subjects`, in order.
    fn gather<'a>(&'a self, subjects: &mut Vec<&'a S>) {
        match &self.form {
            Form::And(conditions) | Form::Or(conditions) => {
                for condition in conditions {
                    condition.gather(subjects);
                }
            }
            Form::Not(condition) => condition.gather(subjects),
            Form::Test { subject, test: _ } => subjects.push(subject),
        }
    }

    /// Returns whether the predicate holds, where `read` gives the value of each subject
    /// that it is asked for, or `None` where it is missing. The conditions that are joined
    /// are taken in order, and those after the first that settles the answer are not read.
    ///
    /// # Errors
    ///
    /// Returns the first error that `read` gives.
    pub fn holds<E>(
        &self,
        read: &mut impl FnMut(&S) -> Result<Option<Value>, E>,
    ) -> Result<bool, E> {
        match &self.form {
            Form::And(conditions) => {
                for condition in conditions {
                    if !condition.holds(read)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Form::Or(conditions) => {
                for condition in conditions {
                    if condition.holds(read)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Form::Not(condition) => Ok(!condition.holds(read)?),
            Form::Test { subject, test } => Ok(test.holds(read(subject)?.as_ref())),
        }
    }
}
