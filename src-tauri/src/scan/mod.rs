//! Scanning: discovering repos under Scan Roots, folding them into the Catalog,
//! and deriving git health and Last Activity.

pub mod activity;
pub mod discover;
pub mod health;
pub mod readme;
pub mod reconcile;

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};

use crate::catalog::{Catalog, Project};
use crate::status::ProjectStatus;
use discover::RootToScan;
use health::Derived;

/// A Project untouched for this many days starts Paused, and later earns the "Pause?" nudge.
pub const INACTIVE_AFTER_DAYS: i64 = 90;

/// Discover repos under the Catalog's Scan Roots, then reconcile.
pub fn scan(catalog: &Catalog, now: DateTime<Utc>) -> Catalog {
    let roots: Vec<RootToScan<'_>> = catalog
        .scan_roots
        .iter()
        .map(|r| RootToScan {
            id: &r.id,
            path: &r.path,
        })
        .collect();
    let found = discover::discover(&roots);
    reconcile::reconcile(catalog, &found, now)
}

/// Starting Status for a new Project (docs/spec.md §4.3): Active if touched within
/// [`INACTIVE_AFTER_DAYS`], otherwise Paused. Unknown activity counts as Active.
pub fn initial_status(last_activity: Option<DateTime<Utc>>, now: DateTime<Utc>) -> ProjectStatus {
    match last_activity {
        Some(when) if now - when >= Duration::days(INACTIVE_AFTER_DAYS) => ProjectStatus::Paused,
        _ => ProjectStatus::Active,
    }
}

/// Folds derived facts into the Catalog: caches Last Activity, and gives Projects that
/// weren't in `known_ids` their starting Status.
pub fn apply_derived(
    catalog: Catalog,
    derived: &HashMap<String, Derived>,
    known_ids: &HashSet<String>,
    now: DateTime<Utc>,
) -> Catalog {
    let projects = catalog
        .projects
        .into_iter()
        .map(|project| {
            let fresh = derived.get(&project.id).and_then(|d| d.last_activity);
            let last_activity = fresh.or(project.last_activity);
            let status = if known_ids.contains(&project.id) {
                project.status
            } else {
                initial_status(last_activity, now)
            };
            Project {
                last_activity,
                status,
                ..project
            }
        })
        .collect();
    Catalog {
        projects,
        ..catalog
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Origin;
    use health::ProjectHealth;
    use std::path::PathBuf;

    fn now() -> DateTime<Utc> {
        "2026-12-01T12:00:00Z".parse().unwrap()
    }

    fn days_ago(d: i64) -> Option<DateTime<Utc>> {
        Some(now() - Duration::days(d))
    }

    fn project(id: &str, status: ProjectStatus, last_activity: Option<DateTime<Utc>>) -> Project {
        Project {
            id: id.into(),
            path: PathBuf::from(id),
            name: id.into(),
            origin: Origin::Discovered,
            scan_root_id: None,
            status,
            tags: vec![],
            description: String::new(),
            description_edited: false,
            suggestion_dismissed_at: None,
            status_edited: false,
            missing: false,
            missing_since: None,
            last_activity,
            added_at: now(),
        }
    }

    fn derived(last_activity: Option<DateTime<Utc>>) -> Derived {
        Derived {
            health: ProjectHealth::NotRepo,
            last_activity,
        }
    }

    #[test]
    fn recent_projects_start_active_and_old_ones_paused() {
        assert_eq!(initial_status(days_ago(89), now()), ProjectStatus::Active);
        assert_eq!(initial_status(days_ago(90), now()), ProjectStatus::Paused);
        assert_eq!(initial_status(None, now()), ProjectStatus::Active);
    }

    #[test]
    fn new_projects_get_a_starting_status_and_known_ones_keep_theirs() {
        let catalog = Catalog {
            projects: vec![
                project("new_old", ProjectStatus::Active, None),
                project("known_old", ProjectStatus::Active, None),
            ],
            ..Catalog::with_scan_roots(vec![])
        };
        let derived = HashMap::from([
            ("new_old".to_string(), derived(days_ago(200))),
            ("known_old".to_string(), derived(days_ago(200))),
        ]);
        let known = HashSet::from(["known_old".to_string()]);

        let out = apply_derived(catalog, &derived, &known, now());

        assert_eq!(out.projects[0].status, ProjectStatus::Paused);
        assert_eq!(out.projects[1].status, ProjectStatus::Active);
    }

    #[test]
    fn caches_fresh_last_activity_and_keeps_the_old_one_when_unknown() {
        let catalog = Catalog {
            projects: vec![
                project("fresh", ProjectStatus::Active, days_ago(30)),
                project("gone", ProjectStatus::Active, days_ago(30)),
            ],
            ..Catalog::with_scan_roots(vec![])
        };
        let derived = HashMap::from([
            ("fresh".to_string(), derived(days_ago(1))),
            ("gone".to_string(), derived(None)),
        ]);
        let known = HashSet::from(["fresh".to_string(), "gone".to_string()]);

        let out = apply_derived(catalog, &derived, &known, now());

        assert_eq!(out.projects[0].last_activity, days_ago(1));
        assert_eq!(out.projects[1].last_activity, days_ago(30));
    }
}
