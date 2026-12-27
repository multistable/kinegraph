// SPDX-License-Identifier: Apache-2.0
//! The name that `init` is given (project §3): a workflow's name (document §1) that opens with a letter, which names the new folder, the workflow and the files of its document and its scenario; and the kind's namespace that it gives, the name with each `-` written `_` (document §2).

use cli_runtime::Expected;
use graphs::WorkflowName;

/// What `<name>` is to be.
pub(crate) const NAME_FORM: &str = "a workflow's name that opens with a letter: groups of lower-case letters and digits, joined by single hyphens, such as `order-refunds`";

/// A name that `init` takes, with the namespace that it gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named {
    /// The workflow's name.
    name: WorkflowName,
    /// The kind's namespace.
    namespace: String,
}

impl Named {
    /// Returns the name that `text` writes, with its namespace, where it is a workflow's name that opens with a letter.
    ///
    /// # Errors
    ///
    /// What the name is to be, where it is not.
    pub(crate) fn written(text: &str) -> Result<Self, Expected> {
        let opens = text.starts_with(|first: char| first.is_ascii_lowercase());
        let namespace = text.replace('-', "_");
        match WorkflowName::written(text) {
            Some(name) if opens && graphs::is_namespace(&namespace) => Ok(Self { name, namespace }),
            Some(_) | None => Err(Expected(NAME_FORM.to_owned())),
        }
    }

    /// Returns the workflow's name.
    pub(crate) fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Returns the kind's namespace.
    pub(crate) fn namespace(&self) -> &str {
        &self.namespace
    }
}
