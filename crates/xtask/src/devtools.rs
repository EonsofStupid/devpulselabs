//! THE DEVTOOLS BOUNDARY (architecture.md §1, §3 and §6; plan `ai-folder`
//! §4.0).
//!
//! Developer-only code is shaken out of the release build, and the gate
//! proves it rather than trusting it:
//! - nothing developer-only is in what the release build links;
//! - no product crate depends on a developer-only crate, except the app,
//!   through its one optional devtools feature;
//! - a crate in `crates/devtools/<tool>` is named `dpl-dev-<tool>`, and a
//!   `dpl-dev-` crate lives nowhere else.
//!
//! Dev-dependencies are allowed in every direction: a test kit exists to be
//! used by product tests, and a test build never ships.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::process::{Command, Stdio};

/// The developer-only crates that do not live in `crates/devtools/` yet. A5
/// moves them there and deletes this list (architecture.md §3, owed).
const OWED: &[&str] = &[
    "dpl-chat-testkit",
    "dpl-coach-overlay",
    "dpl-desktop-spike",
    "egui-pilot-ai-cli",
    "egui-pilot-ai-runner",
    "egui-pilot-ai-runtime",
    "egui-pilot-ai-transport",
];

/// The release build: the exe the operator runs, and the helper that ships
/// beside it (AGENTS.md, "Commands").
const RELEASE_ROOTS: &[&str] = &["devpulselabs", "dpl-lottie-render"];

/// The one product crate allowed an edge into devtools, and only an optional
/// one, which its devtools feature turns on.
const APP: &str = "devpulselabs";

/// Every crate under this folder is developer-only.
const FOLDER: &str = "/crates/devtools/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Normal,
    Build,
    Dev,
}

/// One dependency a workspace member's manifest declares.
#[derive(Debug)]
pub(crate) struct Dep {
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) optional: bool,
}

/// One workspace member, with its manifest path in forward slashes.
#[derive(Debug)]
pub(crate) struct Member {
    pub(crate) name: String,
    pub(crate) manifest: String,
    pub(crate) deps: Vec<Dep>,
}

/// The workspace as cargo resolves it.
#[derive(Debug, Default)]
pub(crate) struct Graph {
    pub(crate) members: Vec<Member>,
    /// Each package's resolved normal dependencies, on every target
    /// platform: what a build links. Dev and build edges are not here.
    pub(crate) linked: BTreeMap<String, BTreeSet<String>>,
}

impl Graph {
    /// Reads `cargo metadata --format-version 1` output, with its resolve.
    pub(crate) fn from_metadata(meta: &serde_json::Value) -> Result<Self, String> {
        let packages = meta["packages"]
            .as_array()
            .ok_or("devtools: metadata has no packages")?;
        let member_ids: BTreeSet<&str> = meta["workspace_members"]
            .as_array()
            .ok_or("devtools: metadata has no workspace members")?
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        let mut names: BTreeMap<&str, String> = BTreeMap::new();
        let mut members = Vec::new();
        for package in packages {
            let id = package["id"].as_str().unwrap_or_default();
            let name = package["name"].as_str().unwrap_or_default().to_owned();
            names.insert(id, name.clone());
            if !member_ids.contains(id) {
                continue;
            }
            let deps = package["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|dep| Dep {
                    name: dep["name"].as_str().unwrap_or_default().to_owned(),
                    kind: match dep["kind"].as_str() {
                        Some("dev") => Kind::Dev,
                        Some("build") => Kind::Build,
                        _ => Kind::Normal,
                    },
                    optional: dep["optional"].as_bool().unwrap_or(false),
                })
                .collect();
            members.push(Member {
                name,
                manifest: package["manifest_path"]
                    .as_str()
                    .unwrap_or_default()
                    .replace('\\', "/"),
                deps,
            });
        }

        let nodes = meta["resolve"]["nodes"]
            .as_array()
            .ok_or("devtools: metadata has no resolve (it must run without --no-deps)")?;
        let mut linked: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for node in nodes {
            let Some(from) = names.get(node["id"].as_str().unwrap_or_default()) else {
                continue;
            };
            let edges = linked.entry(from.clone()).or_default();
            for dep in node["deps"].as_array().into_iter().flatten() {
                let normal = dep["dep_kinds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|kind| kind["kind"].is_null());
                if let (true, Some(to)) =
                    (normal, names.get(dep["pkg"].as_str().unwrap_or_default()))
                {
                    edges.insert(to.clone());
                }
            }
        }
        Ok(Self { members, linked })
    }

    /// The developer-only crates: the owed list, plus the folder.
    pub(crate) fn devtools(&self) -> BTreeSet<String> {
        self.members
            .iter()
            .filter(|member| {
                OWED.contains(&member.name.as_str()) || member.manifest.contains(FOLDER)
            })
            .map(|member| member.name.clone())
            .collect()
    }

    /// For each devtools crate the release build links, the chain of crates
    /// that pulls it in, from a release root.
    fn release_reach(&self, devtools: &BTreeSet<String>) -> Vec<Vec<String>> {
        let mut parent: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut queue: VecDeque<String> = VecDeque::new();
        for root in RELEASE_ROOTS {
            if self.linked.contains_key(*root) && !parent.contains_key(*root) {
                parent.insert((*root).to_owned(), None);
                queue.push_back((*root).to_owned());
            }
        }
        while let Some(at) = queue.pop_front() {
            for next in self.linked.get(&at).into_iter().flatten() {
                if !parent.contains_key(next) {
                    parent.insert(next.clone(), Some(at.clone()));
                    queue.push_back(next.clone());
                }
            }
        }
        devtools
            .iter()
            .filter(|name| parent.contains_key(*name))
            .map(|name| {
                let mut chain = vec![name.clone()];
                let mut at = name.clone();
                while let Some(Some(up)) = parent.get(&at) {
                    chain.push(up.clone());
                    at = up.clone();
                }
                chain.reverse();
                chain
            })
            .collect()
    }

    /// Everything that breaks the boundary, one line each.
    pub(crate) fn problems(&self) -> Vec<String> {
        let devtools = self.devtools();
        let mut problems = Vec::new();

        for chain in self.release_reach(&devtools) {
            problems.push(format!(
                "{}: developer-only, yet the release build links it ({}) — architecture.md §1",
                chain.last().map(String::as_str).unwrap_or_default(),
                chain.join(" → ")
            ));
        }

        for member in self.members.iter().filter(|m| !devtools.contains(&m.name)) {
            for dep in &member.deps {
                if dep.kind == Kind::Dev || !devtools.contains(&dep.name) {
                    continue;
                }
                let app_feature = member.name == APP && dep.kind == Kind::Normal && dep.optional;
                if app_feature {
                    continue;
                }
                let how = match (dep.kind, dep.optional) {
                    (Kind::Build, _) => "a build dependency",
                    (_, true) => "an optional dependency",
                    _ => "a dependency",
                };
                problems.push(if member.name == APP {
                    format!(
                        "{APP}: the app has developer-only `{}` as {how}; its one way in is an \
                         optional dependency behind the devtools feature (architecture.md §1)",
                        dep.name
                    )
                } else {
                    format!(
                        "{}: a product crate with developer-only `{}` as {how}; only the app may \
                         depend on devtools, optionally, through its devtools feature \
                         (architecture.md §1)",
                        member.name, dep.name
                    )
                });
            }
        }

        for member in &self.members {
            match member.manifest.split_once(FOLDER) {
                Some((_, rest)) => {
                    let tool = rest.split('/').next().unwrap_or_default();
                    let expected = format!("dpl-dev-{tool}");
                    if member.name != expected {
                        problems.push(format!(
                            "{}: a crate in crates/devtools/{tool} is named `{expected}` \
                             (architecture.md §4)",
                            member.name
                        ));
                    }
                }
                None if member.name.starts_with("dpl-dev-") => problems.push(format!(
                    "{}: a `dpl-dev-` crate lives in crates/devtools/, not {} (architecture.md §4)",
                    member.name, member.manifest
                )),
                None => {}
            }
        }
        problems
    }
}

/// Runs the boundary on the real workspace: how many devtools crates there
/// are, and what breaks the boundary.
pub(crate) fn audit() -> Result<(usize, Vec<String>), String> {
    // spawn-audit: exempt(developer CLI, not launched from production UI)
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("devtools: cargo metadata spawn failed: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "devtools: cargo metadata failed ({})",
            output.status
        ));
    }
    let meta: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("devtools: metadata parse: {error}"))?;
    let graph = Graph::from_metadata(&meta)?;
    Ok((graph.devtools().len(), graph.problems()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small workspace: the app, a hub, a test kit used by a product
    /// crate's tests, a harness tool that depends on product code, the
    /// renderer helper, and one crate in the devtools folder.
    fn member(name: &str, folder: &str, deps: &[(&str, Kind, bool)]) -> Member {
        Member {
            name: name.to_owned(),
            manifest: format!("D:/repo/crates/{folder}/Cargo.toml"),
            deps: deps
                .iter()
                .map(|(dep, kind, optional)| Dep {
                    name: (*dep).to_owned(),
                    kind: *kind,
                    optional: *optional,
                })
                .collect(),
        }
    }

    fn clean() -> Graph {
        let members = vec![
            member(
                "devpulselabs",
                "app",
                &[
                    ("dpl-hub-home", Kind::Normal, false),
                    ("dpl-chat-testkit", Kind::Normal, true),
                ],
            ),
            member(
                "dpl-hub-home",
                "hubs/home",
                &[("dpl-doc", Kind::Normal, false)],
            ),
            member("dpl-doc", "doc", &[]),
            member(
                "dpl-chat-window",
                "chat/window",
                &[("dpl-chat-testkit", Kind::Dev, false)],
            ),
            member("dpl-chat-testkit", "chat/testkit", &[]),
            member(
                "egui-pilot-ai-runner",
                "egui-pilot-ai-runner",
                &[("dpl-doc", Kind::Normal, false)],
            ),
            member("dpl-lottie-render", "lottie-render", &[]),
            member(
                "dpl-dev-fold",
                "devtools/fold",
                &[("dpl-doc", Kind::Normal, false)],
            ),
        ];
        let mut graph = Graph {
            members,
            linked: BTreeMap::new(),
        };
        // The optional test kit is off in the default build, so the resolve
        // links only the hub and the document crate.
        link(&mut graph, "devpulselabs", &["dpl-hub-home"]);
        link(&mut graph, "dpl-hub-home", &["dpl-doc"]);
        link(&mut graph, "egui-pilot-ai-runner", &["dpl-doc"]);
        link(&mut graph, "dpl-dev-fold", &["dpl-doc"]);
        link(&mut graph, "dpl-lottie-render", &[]);
        graph
    }

    fn link(graph: &mut Graph, from: &str, to: &[&str]) {
        graph
            .linked
            .entry(from.to_owned())
            .or_default()
            .extend(to.iter().map(|name| (*name).to_owned()));
    }

    fn dep_of<'a>(graph: &'a mut Graph, name: &str) -> &'a mut Member {
        graph
            .members
            .iter_mut()
            .find(|member| member.name == name)
            .expect("member")
    }

    #[test]
    fn the_clean_graph_passes_and_the_folder_counts_as_devtools() {
        let graph = clean();
        assert_eq!(graph.problems(), Vec::<String>::new());
        let devtools = graph.devtools();
        assert!(devtools.contains("dpl-dev-fold"));
        assert!(devtools.contains("dpl-chat-testkit"));
        assert!(!devtools.contains("dpl-hub-home"));
    }

    #[test]
    fn a_plain_dependency_of_the_app_fails_twice() {
        let mut graph = clean();
        dep_of(&mut graph, "devpulselabs").deps[1].optional = false;
        link(&mut graph, "devpulselabs", &["dpl-chat-testkit"]);
        let problems = graph.problems();
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(problems[0].contains("release build links it (devpulselabs → dpl-chat-testkit)"));
        assert!(problems[1].starts_with(
            "devpulselabs: the app has developer-only `dpl-chat-testkit` as a dependency"
        ));
    }

    #[test]
    fn a_product_crate_depending_on_devtools_fails_with_its_chain() {
        let mut graph = clean();
        dep_of(&mut graph, "dpl-hub-home").deps.push(Dep {
            name: "egui-pilot-ai-runner".to_owned(),
            kind: Kind::Normal,
            optional: false,
        });
        link(&mut graph, "dpl-hub-home", &["egui-pilot-ai-runner"]);
        let problems = graph.problems();
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(problems[0].contains("(devpulselabs → dpl-hub-home → egui-pilot-ai-runner)"));
        assert!(problems[1].starts_with("dpl-hub-home: a product crate"));
    }

    #[test]
    fn optional_and_build_edges_from_product_crates_fail_too() {
        let mut graph = clean();
        let hub = dep_of(&mut graph, "dpl-hub-home");
        hub.deps.push(Dep {
            name: "dpl-dev-fold".to_owned(),
            kind: Kind::Normal,
            optional: true,
        });
        hub.deps.push(Dep {
            name: "dpl-chat-testkit".to_owned(),
            kind: Kind::Build,
            optional: false,
        });
        let problems = graph.problems();
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(problems
            .iter()
            .any(|p| p.contains("as an optional dependency")));
        assert!(problems.iter().any(|p| p.contains("as a build dependency")));
    }

    #[test]
    fn the_app_may_not_take_a_devtools_build_dependency() {
        let mut graph = clean();
        dep_of(&mut graph, "devpulselabs").deps[1].kind = Kind::Build;
        assert_eq!(graph.problems().len(), 1);
    }

    #[test]
    fn devtools_folder_names_are_held_both_ways() {
        let mut graph = clean();
        dep_of(&mut graph, "dpl-dev-fold").name = "dpl-fold".to_owned();
        graph.members.push(member("dpl-dev-stray", "stray", &[]));
        let problems = graph.problems();
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(problems[0].contains("is named `dpl-dev-fold`"));
        assert!(
            problems[1].starts_with("dpl-dev-stray: a `dpl-dev-` crate lives in crates/devtools/")
        );
    }

    #[test]
    fn metadata_keeps_linked_edges_on_every_platform_and_drops_dev_edges() {
        let meta = serde_json::json!({
            "packages": [
                {"id": "app 0.1", "name": "devpulselabs", "manifest_path": "C:\\r\\crates\\app\\Cargo.toml",
                 "dependencies": [
                    {"name": "dpl-chat-testkit", "kind": null, "optional": true},
                    {"name": "egui_kittest", "kind": "dev", "optional": false}
                 ]},
                {"id": "kit 0.1", "name": "dpl-chat-testkit", "manifest_path": "C:\\r\\crates\\chat\\testkit\\Cargo.toml", "dependencies": []},
                {"id": "win 0.1", "name": "windows", "manifest_path": "C:\\reg\\windows\\Cargo.toml", "dependencies": []},
                {"id": "kittest 0.1", "name": "egui_kittest", "manifest_path": "C:\\reg\\kittest\\Cargo.toml", "dependencies": []}
            ],
            "workspace_members": ["app 0.1", "kit 0.1"],
            "resolve": {"nodes": [
                {"id": "app 0.1", "deps": [
                    {"name": "windows", "pkg": "win 0.1", "dep_kinds": [{"kind": null, "target": "cfg(windows)"}]},
                    {"name": "egui_kittest", "pkg": "kittest 0.1", "dep_kinds": [{"kind": "dev", "target": null}]}
                ]},
                {"id": "kit 0.1", "deps": []}
            ]}
        });
        let graph = Graph::from_metadata(&meta).expect("parses");
        assert_eq!(graph.members.len(), 2);
        assert_eq!(graph.members[0].manifest, "C:/r/crates/app/Cargo.toml");
        assert_eq!(graph.members[0].deps[0].kind, Kind::Normal);
        assert!(graph.members[0].deps[0].optional);
        assert_eq!(graph.members[0].deps[1].kind, Kind::Dev);
        let linked: Vec<&str> = graph.linked["devpulselabs"]
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(linked, ["windows"]);
        assert_eq!(graph.problems(), Vec::<String>::new());
    }

    #[test]
    fn metadata_without_a_resolve_is_refused() {
        let meta = serde_json::json!({"packages": [], "workspace_members": []});
        let error = Graph::from_metadata(&meta).expect_err("no resolve");
        assert!(error.contains("without --no-deps"));
    }
}
