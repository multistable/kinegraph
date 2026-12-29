// SPDX-License-Identifier: Apache-2.0
//! What a refusal says of a setting that names a file, whichever setting it is, where the folder that the program was started in is gone. What a path names is [`reach::probed`]'s to say, and each setting that names a file writes its own refusal from it.

/// Returns the change of a refusal of the setting `name`, which names a file, where its path is relative and the folder that the program was started in is gone.
pub(crate) fn no_folder(name: &str) -> String {
    format!(
        "Give `{name}` an absolute path, or start the server in a folder that is there: a relative path is read from the folder that the program was started in, which is gone."
    )
}
