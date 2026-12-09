//! Triage for the PR review pipeline: what `gh` reports ([`model`]), the
//! facts computed from it ([`lane`], [`marker`], [`git`]), and the bucket each
//! PR lands in ([`bucket`], [`board`]).

pub mod args;
pub mod badges;
pub mod board;
pub mod bucket;
pub mod gh;
pub mod git;
pub mod lane;
pub mod marker;
pub mod model;
pub mod render;
pub mod run;

#[cfg(test)]
mod args_tests;
#[cfg(test)]
mod badges_tests;
#[cfg(test)]
mod board_tests;
#[cfg(test)]
mod bucket_tests;
#[cfg(test)]
mod lane_tests;
#[cfg(test)]
mod marker_tests;
#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod test_support;
