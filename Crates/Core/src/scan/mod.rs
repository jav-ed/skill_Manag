//! Finding projects: every `.agents/skills` directory below the scan root, and the skill folders in it.

mod error;
mod links;
mod prune;
mod single;
mod targets;
mod walk;

pub use error::{ScanError, ScanIssue};
pub use links::{first_link_above, same_folder};
pub use prune::{NOISE_DIRS, ScanOptions};
pub use single::project_report;
pub use targets::{Target, TargetSet, all_targets, push_targets, sync_targets};
pub use walk::{ScanCounts, ScanReport, SkillsDir, scan, scan_with_progress};

#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod progress_tests;
#[cfg(test)]
mod safety_tests;
#[cfg(test)]
mod tests;
