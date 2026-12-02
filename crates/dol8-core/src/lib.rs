pub mod backend;
pub mod compare;
pub mod deps;
pub mod detect;
pub mod doctor;
pub mod gate;
pub mod meter;
pub mod report;
pub mod runner;
pub mod stats;
pub mod thermal;
pub mod watch;

pub use backend::{Backend, BackendError, Confidence, Measurement};
pub use detect::{best_backend, machine_info, MachineInfo, TierInfo};
pub use meter::Meter;

#[cfg(test)]
mod tests;
