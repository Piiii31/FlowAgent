//! Looking at a repository that is not a skill, and fetching all of it.

use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;
use std::time::Duration;

use skill_hub::*;

const API: &str = "https://api.github.com";
const RAW: &str = "https://raw.githubusercontent.com";
const SHA: &str = "2222222222222222222222222222222222222222";

#[derive(Default)]
struct FakeWeb {
    pages: HashMap<String, Vec<u8>>,
    asked: Mutex<Vec<String>>,
}

impl FakeWeb {
    fn page(mut self, url: String, body: impl Into<Vec<u8>>) -> Self {
        self.pages.insert(url, body.into());
        self
    }

    fn repo(self, repo: &str, files: &[(&str, &str)]) -> Self {
        let tree: Vec<String> = files
            .iter()
            .map(|(path, text)| {
                format!(
                    r#"{{"path":"{path}","mode":"100644","type":"blob","size":{}}}"#,
                    text.len()
                )
            })
            .collect();
        let mut web = self
            .page(
                format!("{API}/repos/{repo}"),
                r#"{"default_branch":"main"}"#,
            )
            .page(
                format!("{API}/repos/{repo}/commits/main"),
                format!(r#"{{"sha":"{SHA}"}}"#),
            )
            .page(
                format!("{API}/repos/{repo}/git/trees/{SHA}?recursive=1"),
                format!(r#"{{"tree":[{}],"truncated":false}}"#, tree.join(",")),
            );
        for (path, text) in files {
            web = web.page(format!("{RAW}/{repo}/{SHA}/{path}"), *text);
        }
        web
    }
}

impl Fetch for FakeWeb {
    async fn get(&self, url: &str, _max_age: Duration) -> Result<Vec<u8>, HubError> {
        self.asked.lock().unwrap().push(url.to_string());
        self.pages
            .get(url)
            .cloned()
            .ok_or_else(|| HubError::NotFound(url.to_string()))
    }
}

#[tokio::test]
async fn a_repository_is_read_at_one_commit_with_its_readme() {
    let web = FakeWeb::default().repo(
        "someone/lead-finder",
        &[
            ("README.md", "# Lead finder\nRun `python main.py`."),
            ("main.py", "print('hi')"),
            ("src/util.py", "x = 1"),
            ("requirements.txt", "requests"),
        ],
    );
    let hub = Hub::new(web);
    let look = hub.look("someone/lead-finder", None).await.unwrap();
    assert_eq!(look.sha, SHA);
    assert!(look.readme.contains("python main.py"));
    assert_eq!(look.files, 4);
    assert!(look.root.contains(&"requirements.txt".to_string()));
    assert!(!look.root.iter().any(|name| name.contains('/')));
}

#[tokio::test]
async fn a_readme_in_any_case_is_found_and_none_is_fine() {
    let web = FakeWeb::default().repo("a/b", &[("readme.rst", "Hello"), ("x.py", "")]);
    assert_eq!(
        Hub::new(web).look("a/b", None).await.unwrap().readme,
        "Hello"
    );

    let web = FakeWeb::default().repo("a/c", &[("x.py", "")]);
    assert_eq!(Hub::new(web).look("a/c", None).await.unwrap().readme, "");
}

#[tokio::test]
async fn a_given_commit_is_not_looked_up_again() {
    let web = FakeWeb::default().repo("a/b", &[("README.md", "x")]);
    let hub = Hub::new(web);
    hub.look("a/b", Some(SHA)).await.unwrap();
    let asked = hub.fetch().asked.lock().unwrap().clone();
    assert!(
        !asked.iter().any(|url| url.contains("/commits/")),
        "{asked:?}"
    );
}

#[tokio::test]
async fn repositories_are_searched_by_the_words_asked_for() {
    let url = format!(
        "{API}/search/repositories?q=google%20maps%20leads%20archived%3Afalse&sort=stars&order=desc&per_page=30"
    );
    let item = |name: &str, stars: u32| {
        format!(
            r#"{{"full_name":"{name}","description":"d","stargazers_count":{stars},"forks_count":0,"pushed_at":"2999-01-01T00:00:00Z","archived":false}}"#
        )
    };
    let web = FakeWeb::default().page(
        url,
        format!(
            r#"{{"items":[{},{}]}}"#,
            item("a/small", 5),
            item("b/big", 900)
        ),
    );
    let hits = Hub::new(web)
        .search_repos("google maps leads", 5)
        .await
        .unwrap();
    assert_eq!(hits[0].full_name, "b/big");
    assert_eq!(hits.len(), 2);
}

fn archive(entries: &[(&str, &[u8], tar::EntryType)]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (path, data, kind) in entries {
        let mut header = tar::Header::new_gnu();
        // `set_path` refuses `..`, which is what a hostile archive would hold.
        let name = header.as_old_mut();
        name.name[..path.len()].copy_from_slice(path.as_bytes());
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_entry_type(*kind);
        header.set_cksum();
        builder.append(&header, *data).unwrap();
    }
    let tar = builder.into_inner().unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&tar).unwrap();
    gz.finish().unwrap()
}

fn tarball_url(repo: &str) -> String {
    format!("{API}/repos/{repo}/tarball/{SHA}")
}

#[tokio::test]
async fn all_of_a_repository_is_unpacked_without_its_top_folder() {
    use tar::EntryType::{Directory, Regular, Symlink};
    let tgz = archive(&[
        ("someone-lead-finder-2222222/", b"", Directory),
        ("someone-lead-finder-2222222/main.py", b"print(1)", Regular),
        ("someone-lead-finder-2222222/src/util.py", b"x = 1", Regular),
        ("someone-lead-finder-2222222/link", b"", Symlink),
    ]);
    let hub = Hub::new(FakeWeb::default().page(tarball_url("someone/lead-finder"), tgz));
    let files = hub.archive("someone/lead-finder", SHA).await.unwrap();
    let mut paths: Vec<&str> = files.files.iter().map(|f| f.path.as_str()).collect();
    paths.sort();
    assert_eq!(paths, ["main.py", "src/util.py"]);
    assert_eq!(files.skipped.len(), 1);
    assert_eq!(files.files[0].bytes, b"print(1)");
}

#[tokio::test]
async fn an_archive_that_climbs_out_of_its_folder_is_refused() {
    use tar::EntryType::Regular;
    for bad in [
        "top/../../evil.py",
        "top/a/../../../evil.py",
        "/etc/passwd",
        "top/..\\evil.py",
    ] {
        let tgz = archive(&[("top/ok.py", b"1", Regular), (bad, b"2", Regular)]);
        let hub = Hub::new(FakeWeb::default().page(tarball_url("a/b"), tgz));
        let result = hub.archive("a/b", SHA).await;
        assert!(
            matches!(result, Err(HubError::UnsafePath(_))),
            "{bad}: {result:?}"
        );
    }
}

#[tokio::test]
async fn git_folders_and_our_own_note_are_never_written() {
    use tar::EntryType::Regular;
    let tgz = archive(&[
        ("top/ok.py", b"1", Regular),
        ("top/.git/config", b"x", Regular),
        ("top/.flowagent.json", b"{}", Regular),
        ("top/odd:name.txt", b"x", Regular),
    ]);
    let hub = Hub::new(FakeWeb::default().page(tarball_url("a/b"), tgz));
    let files = hub.archive("a/b", SHA).await.unwrap();
    assert_eq!(files.files.len(), 1);
    assert_eq!(files.skipped.len(), 3);
}

#[tokio::test]
async fn an_archive_is_only_taken_for_a_full_commit() {
    let hub = Hub::new(FakeWeb::default());
    assert!(matches!(
        hub.archive("a/b", "main").await,
        Err(HubError::BadResponse(_))
    ));
}

#[tokio::test]
async fn things_that_are_not_an_archive_are_an_error_not_a_crash() {
    let hub = Hub::new(FakeWeb::default().page(tarball_url("a/b"), b"not gzip".to_vec()));
    assert!(hub.archive("a/b", SHA).await.is_err());
}
