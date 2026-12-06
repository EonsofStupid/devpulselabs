//! The work taxonomy (plan `backend-postgres` §3.5): kinds of work, as data.
//! A boundary (Development, Content) holds tasks (Planning, Video). A bot
//! belongs to one boundary and is tied to any of its tasks; workflows (D4)
//! will hang off tasks too.
//!
//! - **The seed** is `library/taxonomy/work.json` (`dpl.taxonomy/1`),
//!   compiled in; its schema is `schemas/taxonomy.v1.schema.json`.
//! - **The operator's own** boundaries and tasks are backend records, added
//!   while the app runs. [`TaxonomyStore`] is the port; `dpl-backend`
//!   implements it. Nothing here does IO.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The document's version. A newer major is refused.
pub const TAXONOMY_SCHEMA: &str = "dpl.taxonomy/1";

/// The compiled-in seed.
const SEED: &str = include_str!("../library/taxonomy/work.json");

/// A taxonomy as authored: the seed's shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxonomyDoc {
    pub schema: String,
    pub id: String,
    pub name: String,
    pub boundaries: Vec<BoundarySeed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundarySeed {
    pub slug: String,
    pub name: String,
    pub tasks: Vec<TaskSeed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskSeed {
    pub slug: String,
    pub name: String,
}

/// Whether `text` is a slug: lower-case ASCII words joined by hyphens.
pub fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && text.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// A slug from a name the operator typed: "Code review!" is `code-review`.
/// `None` when nothing usable is left.
pub fn slug(name: &str) -> Option<String> {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    (!words.is_empty()).then(|| words.join("-"))
}

impl TaxonomyDoc {
    /// Reads and checks one taxonomy document.
    pub fn parse(text: &str) -> Result<Self, String> {
        let doc: Self =
            serde_json::from_str(text).map_err(|error| format!("the taxonomy: {error}"))?;
        doc.validate()?;
        Ok(doc)
    }

    /// The rules the schema cannot say: unique slugs, at every level.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != TAXONOMY_SCHEMA {
            return Err(format!(
                "the taxonomy is `{}`; this build reads `{TAXONOMY_SCHEMA}`",
                self.schema
            ));
        }
        if !is_slug(&self.id) {
            return Err(format!("`{}` is not a slug", self.id));
        }
        let mut boundaries = BTreeSet::new();
        for boundary in &self.boundaries {
            if !is_slug(&boundary.slug) || boundary.name.trim().is_empty() {
                return Err(format!(
                    "the boundary `{}` needs a slug and a name",
                    boundary.slug
                ));
            }
            if !boundaries.insert(boundary.slug.as_str()) {
                return Err(format!("the boundary `{}` is listed twice", boundary.slug));
            }
            let mut tasks = BTreeSet::new();
            for task in &boundary.tasks {
                if !is_slug(&task.slug) || task.name.trim().is_empty() {
                    return Err(format!("the task `{}` needs a slug and a name", task.slug));
                }
                if !tasks.insert(task.slug.as_str()) {
                    return Err(format!(
                        "the task `{}` is listed twice in `{}`",
                        task.slug, boundary.slug
                    ));
                }
            }
        }
        if self.boundaries.is_empty() {
            return Err("the taxonomy has no boundary".to_owned());
        }
        Ok(())
    }
}

/// The compiled-in seed, checked.
pub fn seed() -> Result<TaxonomyDoc, String> {
    TaxonomyDoc::parse(SEED)
}

/// A boundary as the backend holds it, with its tasks in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boundary {
    pub id: String,
    pub slug: String,
    pub name: String,
    /// From the seed: not the operator's to remove.
    pub seeded: bool,
    pub tasks: Vec<Task>,
}

/// A task as the backend holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub seeded: bool,
}

/// The port: what the taxonomy needs from a store. Errors are in plain
/// words, for the operator.
pub trait TaxonomyStore {
    /// Every boundary with its tasks, seed order first.
    fn boundaries(&mut self) -> Result<Vec<Boundary>, String>;
    /// Adds a task the operator named to a boundary.
    fn add_task(&mut self, boundary_id: &str, name: &str) -> Result<Task, String>;
    /// Removes a task the operator added. A seeded task is refused.
    fn remove_task(&mut self, task_id: &str) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seed_reads_and_holds_the_planned_boundaries() {
        let doc = seed().expect("the seed is valid");
        let names: Vec<(&str, Vec<&str>)> = doc
            .boundaries
            .iter()
            .map(|b| {
                (
                    b.slug.as_str(),
                    b.tasks.iter().map(|t| t.slug.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(
            names,
            [
                (
                    "development",
                    vec![
                        "planning",
                        "research",
                        "brainstorming",
                        "code",
                        "review",
                        "testing"
                    ]
                ),
                (
                    "content",
                    vec!["writing", "image", "video", "slides", "audio"]
                ),
            ]
        );
    }

    #[test]
    fn the_seed_matches_its_schema() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../schemas/taxonomy.v1.schema.json");
        let schema: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("schema")).expect("json");
        let validator = jsonschema::validator_for(&schema).expect("schema compiles");
        let seed: serde_json::Value = serde_json::from_str(SEED).expect("json");
        let errors: Vec<String> = validator
            .iter_errors(&seed)
            .map(|e| e.to_string())
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
        let mut bad = seed.clone();
        bad["boundaries"][0]["slug"] = "Not A Slug".into();
        assert!(!validator.is_valid(&bad), "the schema is load-bearing");
    }

    #[test]
    fn duplicates_and_newer_versions_are_refused() {
        let mut doc = seed().expect("seed");
        doc.boundaries[1].slug = "development".into();
        assert!(doc.validate().unwrap_err().contains("listed twice"));
        let mut doc = seed().expect("seed");
        let first = doc.boundaries[0].tasks[0].clone();
        doc.boundaries[0].tasks.push(first);
        assert!(doc.validate().unwrap_err().contains("listed twice"));
        let mut doc = seed().expect("seed");
        doc.schema = "dpl.taxonomy/2".into();
        assert!(doc.validate().is_err());
    }

    #[test]
    fn a_typed_name_becomes_a_slug() {
        assert_eq!(slug("Code review!").as_deref(), Some("code-review"));
        assert_eq!(slug("  3D  Renders ").as_deref(), Some("3d-renders"));
        assert_eq!(slug("!!!"), None);
        assert!(is_slug("code-review"));
        assert!(!is_slug("Code"));
        assert!(!is_slug("a--b"));
        assert!(!is_slug(""));
    }
}
