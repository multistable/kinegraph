// SPDX-License-Identifier: Apache-2.0
//! What the program prints for an invocation: its line, of the form of command line §2, with the codes and the reasons of its refusals (command line §4, §5).

mod code;
mod program_reason;
mod setting;

pub use code::Code;
pub use program_reason::ProgramReason;
pub use setting::{Layer, SettingRefusal};
