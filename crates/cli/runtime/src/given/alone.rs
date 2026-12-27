// SPDX-License-Identifier: Apache-2.0
//! The one folder that a leaf takes (command line §8): the folder named, read from the folder in which the program was started where it is relative, or that folder itself where none is named, taken as the system resolves it. A file there is `invalid_argument` of `folder`, and nothing there, or a path that goes through a file as though it were a folder, is `no_file`, with the path as it was read; where the folder in which the program was started cannot be read, a relative path, or none, is `no_file` of the path as it was given, `.` for none. A folder that the system refuses to say anything of is `read_refused`, with what it said.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use output::{FileRefused, InvalidArgument, NoFile, ProgramRefusal};

use super::cut_path;
use super::file::resolved;
use super::folder::same_file;

/// What `folder` is to be, where a file stands at it.
const FOLDER_FORM: &str = "a folder";

/// Returns the folder that `named` names, read from the folder that `folder` gives where it is relative, or that folder itself where none is named, as the system resolves it.
///
/// # Errors
///
/// `no_file` where nothing stands there, or the folder in which the program was started cannot be read; `invalid_argument` of `folder` where a file stands there; `read_refused` where the system refuses to say what stands there.
pub fn one_folder(
    named: Option<&Path>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<PathBuf, ProgramRefusal> {
    let path = match named {
        Some(named) => resolved(named, folder).ok_or_else(|| no_file(named))?,
        None => folder().ok_or_else(|| no_file(Path::new(".")))?,
    };
    match fs::metadata(&path) {
        Ok(metadata) if metadata.is_dir() => Ok(same_file(&path)),
        Ok(_) => Err(ProgramRefusal::InvalidArgument(InvalidArgument {
            argument: "folder".to_owned(),
            expected: FOLDER_FORM.to_owned(),
            valid: None,
        })),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Err(no_file(&path))
        }
        Err(error) => Err(ProgramRefusal::ReadRefused(FileRefused {
            path: cut_path(&path),
            why: error.to_string(),
        })),
    }
}

/// Returns the refusal of `path`, at which nothing stands.
fn no_file(path: &Path) -> ProgramRefusal {
    ProgramRefusal::NoFile(NoFile {
        path: cut_path(path),
    })
}
