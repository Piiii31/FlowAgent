//! Browsing and installing skills from the app: list a repository, review what
//! the chosen skills can do, then install exactly what was reviewed.

use std::path::Path;

use serde::Serialize;
use skill_hub::{
    install, parse_source, scan, Fetch, Hub, Origin, RemoteSkill, SkillFiles, Snapshot,
};

/// The most of a SKILL.md the review screen is sent.
const MOST_INSTRUCTIONS: usize = 20_000;

#[derive(Debug, Clone, Serialize)]
pub struct Listing {
    pub repo: String,
    pub sha: String,
    pub skills: Vec<ListedSkill>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListedSkill {
    pub name: String,
    /// The folder in the repository.
    pub path: String,
    pub files: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Review {
    pub repo: String,
    pub sha: String,
    pub skills: Vec<ReviewedSkill>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReviewedSkill {
    pub name: String,
    pub path: String,
    pub files: Vec<String>,
    pub risky: Vec<String>,
    pub notes: Vec<String>,
    /// The text of SKILL.md, shortened when very long.
    pub instructions: String,
}

async fn snapshot<F: Fetch>(
    hub: &Hub<F>,
    repo: &str,
    git_ref: Option<&str>,
) -> Result<Snapshot, String> {
    let mut source = parse_source(repo).map_err(|e| e.to_string())?;
    if let Some(git_ref) = git_ref {
        // Checked like any other version, because it goes into a web address.
        parse_source(&format!("{}@{git_ref}", source.repo)).map_err(|e| e.to_string())?;
        source.git_ref = Some(git_ref.to_string());
    }
    hub.snapshot(&source).await.map_err(|e| e.to_string())
}

pub async fn list_repo<F: Fetch>(hub: &Hub<F>, repo: &str) -> Result<Listing, String> {
    let snapshot = snapshot(hub, repo, None).await?;
    Ok(Listing {
        skills: snapshot
            .skills
            .iter()
            .map(|skill| ListedSkill {
                name: skill.name.clone(),
                path: skill.path.clone(),
                files: skill.files.len(),
            })
            .collect(),
        repo: snapshot.repo,
        sha: snapshot.sha,
    })
}

/// The skills in these folders, downloaded.
async fn fetch<F: Fetch>(
    hub: &Hub<F>,
    snapshot: &Snapshot,
    paths: &[String],
) -> Result<Vec<(RemoteSkill, SkillFiles)>, String> {
    let mut found = Vec::new();
    for path in paths {
        let path = path.trim_matches('/');
        let skill = snapshot
            .skills
            .iter()
            .find(|skill| skill.path == path)
            .ok_or_else(|| format!("{} has no skill in `{path}`", snapshot.repo))?;
        let files = hub
            .download(snapshot, skill)
            .await
            .map_err(|e| e.to_string())?;
        found.push((skill.clone(), files));
    }
    Ok(found)
}

pub async fn review<F: Fetch>(
    hub: &Hub<F>,
    repo: &str,
    git_ref: Option<&str>,
    paths: &[String],
) -> Result<Review, String> {
    let snapshot = snapshot(hub, repo, git_ref).await?;
    let skills = fetch(hub, &snapshot, paths)
        .await?
        .into_iter()
        .map(|(skill, files)| {
            let report = scan(&files);
            let instructions = files
                .files
                .iter()
                .find(|file| file.path.eq_ignore_ascii_case("SKILL.md"))
                .map(|file| {
                    String::from_utf8_lossy(&file.bytes)
                        .chars()
                        .take(MOST_INSTRUCTIONS)
                        .collect()
                })
                .unwrap_or_default();
            ReviewedSkill {
                name: skill.name,
                path: skill.path,
                files: files.files.into_iter().map(|file| file.path).collect(),
                risky: report.risky,
                notes: report.notes,
                instructions,
            }
        })
        .collect();
    Ok(Review {
        repo: snapshot.repo,
        sha: snapshot.sha,
        skills,
    })
}

/// Installs into `target` from one exact commit, so what was reviewed is what
/// gets installed. Returns the names.
pub async fn install_reviewed<F: Fetch>(
    hub: &Hub<F>,
    repo: &str,
    sha: &str,
    paths: &[String],
    target: &Path,
    allow_risky: bool,
) -> Result<Vec<String>, String> {
    if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("a review gives the full commit; install that".into());
    }
    let snapshot = snapshot(hub, repo, Some(sha)).await?;
    let found = fetch(hub, &snapshot, paths).await?;
    if !allow_risky && found.iter().any(|(_, files)| !scan(files).risky.is_empty()) {
        return Err(
            "some of these are risky: they run commands or give themselves tools. \
             Agree to that to install them"
                .into(),
        );
    }
    let mut names = Vec::new();
    for (skill, files) in found {
        let origin = Origin {
            repo: snapshot.repo.clone(),
            path: skill.path,
            sha: snapshot.sha.clone(),
        };
        install(&files, &skill.name, &origin, target, true).map_err(|e| e.to_string())?;
        names.push(skill.name);
    }
    Ok(names)
}
