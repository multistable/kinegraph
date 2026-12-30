// SPDX-License-Identifier: Apache-2.0
//! A setting that names a file that is to be there, whichever setting it is, and its refusal where the server cannot read it (settings §4.8); and what a refusal says of any setting that names a file where the folder that the program was started in is gone. What a path names is [`reach::probed`]'s to say, and `store.data`, whose file may be missing, writes its own refusal from it.

use std::path::PathBuf;

use reach::{Probed, probed};

use crate::SettingRefusal;
use crate::layer::Read;
use crate::read::Refused;
use crate::table::Setting;

/// Returns the change of a refusal of the setting `name`, which names a file, where its path is relative and the folder that the program was started in is gone.
pub(crate) fn no_folder(name: &str) -> String {
    format!(
        "Give `{name}` an absolute path, or start the server in a folder that is there: a relative path is read from the folder that the program was started in, which is gone."
    )
}

/// Returns the file that `path`, the value of `setting`, names, read from the folder that `folder` gives where it is relative, where the server can read it. A file that is not there is refused: nothing makes it. No refusal repeats the path.
///
/// # Errors
///
/// [`Refused`] where the server cannot read it, with its refusal put in `refusals`.
pub(crate) fn readable(
    setting: &Setting,
    path: &Read<PathBuf>,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Result<PathBuf, Refused> {
    let name = setting.name;
    let change = match probed(&path.value, folder) {
        Probed::Readable(file) => return Ok(file),
        Probed::Missing(_) => {
            format!("Name in `{name}` a file that this server can read: it is not there.")
        }
        Probed::NoFolder => no_folder(name),
        Probed::Unreadable(why) => {
            format!("Name in `{name}` a file that this server can read: {why}.")
        }
    };
    refusals.push(SettingRefusal::new(name, path.layer, change));
    Err(Refused)
}
