// SPDX-License-Identifier: Apache-2.0
//! What `init` writes of a project in Python (project §3): the project file, the worker's program, the file by which uv builds and starts it, the lock file that the program gives, and `.gitignore`. Each text holds `<name>`, the name that `init` was given, `<namespace>`, the kind's namespace, and `<version>`, the program's version as Python spells it, where it names them.

/// The project file: uv starts the worker's program, and hands it every word after its own.
pub(crate) const PROJECT_FILE: &str = r#"project = 1

[[workers]]
command = ["uv", "run", "worker.py"]
"#;

/// The worker's program, which carries the kind `<namespace>.greet@1`.
pub(crate) const CODE: &str = r#""""The worker's program: it carries the project's kind, and gives its manifest when asked."""

from typing import Annotated

from pydantic import BaseModel, ConfigDict

from kinegraph import Example, Job, Takes, Worker, effect


class Greet(BaseModel):
    """What a greeting takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    name: Annotated[str, Takes.expression]
    """Who is greeted."""


class Greeted(BaseModel):
    """What a greeting gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    greeting: str
    """What they are told."""


EXAMPLE = Example(Greet(name="Ada"), Greeted(greeting="Hello, Ada."))


@effect("<namespace>.greet@1", examples=[EXAMPLE])
async def greet(job: Job, config: Greet) -> Greeted:
    """Greet someone by name."""
    return Greeted(greeting=f"Hello, {config.name}.")


if __name__ == "__main__":
    Worker([greet]).run()
"#;

/// The file by which uv builds and starts the program: it names its project `<name>-worker`, as the build file of a project in Rust names its package; it names the library at the program's version, exactly, and says nothing of where it is found. It states no build system, so uv builds no package of the project.
pub(crate) const BUILD_FILE: &str = r#"[project]
name = "<name>-worker"
version = "0.1.0"
requires-python = ">=3.11"
dependencies = ["kinegraph==<version>"]
"#;

/// The lock file, what the program gives for `--manifests`, byte for byte.
pub(crate) const LOCK_FILE: &str = concat!(
    r#"{"lock":1,"kinds":[{"shape":"effect","manifest":1,"kind":"<namespace>.greet","version":"1","description":"Greet someone by name.","config":{"additionalProperties":false,"description":"What a greeting takes.","properties":{"name":{"description":"Who is greeted.","type":"string","x-takes":"expression"}},"required":["name"],"type":"object"},"ports":{"main":{"schema":{"description":"What a greeting gives.","properties":{"greeting":{"description":"What they are told.","type":"string"}},"required":["greeting"],"type":"object"}}},"examples":[{"with":{"name":"Ada"},"port":"main","output":{"greeting":"Hello, Ada."}}]}]}"#,
    "\n"
);

/// `.gitignore`: the folders that uv and Python write into.
pub(crate) const IGNORED: &str = ".venv/\n__pycache__/\n";
