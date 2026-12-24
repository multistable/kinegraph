// SPDX-License-Identifier: Apache-2.0
//! The runners' suite against the machine's own steps: a driver that applies each occurrence as a runner would, at its instant, passes it whatever its run's id, and numbers its record from the start's write; a case settles its attempts as it says, and gives the graph that the check makes of it; and a driver planted with each fault of a runner breaks the clause that names it; and the clock's suite, over a clock that the test moves and over clocks planted with a fault.

extern crate runs as kinegraph_runs;

#[cfg(test)]
mod cases;
#[cfg(test)]
mod clock;
#[cfg(test)]
mod machine;
#[cfg(test)]
mod moved;
#[cfg(test)]
mod passes;
#[cfg(test)]
mod planted;
#[cfg(test)]
mod settlements;
