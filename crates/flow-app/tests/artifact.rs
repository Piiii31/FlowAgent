use std::fs;

use flow_app::artifact::{self, Kind};

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn a_file_is_known_by_its_ending() {
    let kind = |name: &str| artifact::kind_of(name).0;
    assert_eq!(kind("a.PNG"), Kind::Image);
    assert_eq!(kind("pics/b.jpeg"), Kind::Image);
    assert_eq!(kind("c.mp4"), Kind::Video);
    assert_eq!(kind("d.wav"), Kind::Audio);
    assert_eq!(kind("e.pdf"), Kind::Pdf);
    assert_eq!(kind("f.csv"), Kind::Table);
    assert_eq!(kind("g.md"), Kind::Text);
    assert_eq!(kind("h.xlsx"), Kind::Other);
    assert_eq!(kind("no-ending"), Kind::Other);
}

#[test]
fn a_picture_is_read_for_the_window_as_encoded_bytes() {
    let dir = folder();
    fs::write(dir.path().join("dot.png"), [0x89, b'P', b'N', b'G']).unwrap();

    let file = artifact::read(dir.path(), "dot.png").unwrap();

    assert_eq!(file.kind, Kind::Image);
    assert_eq!(file.mime, "image/png");
    assert_eq!(file.name, "dot.png");
    assert_eq!(file.bytes, 4);
    assert!(file.openable);
    assert_eq!(file.data.as_deref(), Some("iVBORw=="));
    assert!(file.note.is_none());
}

#[test]
fn encoding_matches_the_standard_for_every_length_of_the_end() {
    assert_eq!(artifact::encode(b""), "");
    assert_eq!(artifact::encode(b"f"), "Zg==");
    assert_eq!(artifact::encode(b"fo"), "Zm8=");
    assert_eq!(artifact::encode(b"foo"), "Zm9v");
    assert_eq!(artifact::encode(b"foob"), "Zm9vYg==");
    assert_eq!(artifact::encode(b"fooba"), "Zm9vYmE=");
    assert_eq!(artifact::encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn a_table_and_a_text_come_as_text_and_a_long_one_is_cut() {
    let dir = folder();
    fs::write(dir.path().join("t.csv"), "a,b\n1,2\n").unwrap();
    fs::write(
        dir.path().join("long.txt"),
        "x".repeat(artifact::MOST_TEXT + 10),
    )
    .unwrap();

    let table = artifact::read(dir.path(), "t.csv").unwrap();
    assert_eq!(table.kind, Kind::Table);
    assert_eq!(table.text.as_deref(), Some("a,b\n1,2\n"));
    assert!(table.data.is_none());

    let long = artifact::read(dir.path(), "long.txt").unwrap();
    assert_eq!(long.text.as_ref().unwrap().len(), artifact::MOST_TEXT);
    assert!(
        long.note.as_deref().unwrap().contains("first part"),
        "{:?}",
        long.note
    );
}

#[test]
fn a_file_too_big_to_show_is_described_and_not_sent() {
    let dir = folder();
    let big = vec![0u8; artifact::MOST_IMAGE as usize + 1];
    fs::write(dir.path().join("huge.png"), big).unwrap();

    let file = artifact::read(dir.path(), "huge.png").unwrap();

    assert!(file.data.is_none());
    assert!(
        file.note.as_deref().unwrap().contains("too big"),
        "{:?}",
        file.note
    );
    assert_eq!(file.bytes, artifact::MOST_IMAGE + 1);
}

#[test]
fn a_pdf_and_other_files_are_described_and_not_sent() {
    let dir = folder();
    fs::write(dir.path().join("r.pdf"), b"%PDF-1.4").unwrap();
    fs::write(dir.path().join("x.xlsx"), b"PK").unwrap();

    for name in ["r.pdf", "x.xlsx"] {
        let file = artifact::read(dir.path(), name).unwrap();
        assert!(file.data.is_none() && file.text.is_none(), "{name}");
    }
}

#[test]
fn a_file_may_be_named_by_its_full_path_when_it_is_inside_the_folder() {
    let dir = folder();
    fs::create_dir(dir.path().join("out")).unwrap();
    let inside = dir.path().join("out").join("a.png");
    fs::write(&inside, b"x").unwrap();

    let file = artifact::read(dir.path(), inside.to_str().unwrap()).unwrap();

    assert_eq!(file.name, "a.png");
}

#[test]
fn a_file_outside_the_folder_is_never_read() {
    let dir = folder();
    let elsewhere = folder();
    let secret = elsewhere.path().join("secret.txt");
    fs::write(&secret, "no").unwrap();

    let by_path = artifact::read(dir.path(), secret.to_str().unwrap()).unwrap_err();
    assert!(by_path.contains("outside"), "{by_path}");

    // Going up out of the folder with `..` is the same thing: both sit in the same parent.
    let up = format!(
        "../{}/secret.txt",
        elsewhere.path().file_name().unwrap().to_str().unwrap()
    );
    let by_dots = artifact::read(dir.path(), &up).unwrap_err();
    assert!(by_dots.contains("outside"), "{by_dots}");
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_of_the_folder_is_not_followed() {
    let dir = folder();
    let elsewhere = folder();
    fs::write(elsewhere.path().join("secret.txt"), "no").unwrap();
    std::os::unix::fs::symlink(
        elsewhere.path().join("secret.txt"),
        dir.path().join("link.txt"),
    )
    .unwrap();

    let error = artifact::read(dir.path(), "link.txt").unwrap_err();

    assert!(error.contains("outside"), "{error}");
}

#[test]
fn a_missing_file_a_folder_and_no_folder_each_say_what_is_wrong() {
    let dir = folder();
    fs::create_dir(dir.path().join("a_folder")).unwrap();

    assert!(artifact::read(dir.path(), "nope.png")
        .unwrap_err()
        .contains("not there"));
    assert!(artifact::read(dir.path(), "a_folder")
        .unwrap_err()
        .contains("not a file"));
    assert!(artifact::read(std::path::Path::new(""), "a.png")
        .unwrap_err()
        .contains("folder"));
}

#[test]
fn only_the_files_that_are_safe_to_open_are_opened_by_the_system() {
    for name in [
        "a.png", "b.mp4", "c.mp3", "d.pdf", "e.csv", "f.md", "g.xlsx", "h.docx",
    ] {
        assert!(artifact::may_open(name), "{name}");
    }
    for name in [
        "run.exe",
        "x.bat",
        "y.ps1",
        "z.lnk",
        "w.js",
        "q.sh",
        "unknown.bin",
        "noending",
    ] {
        assert!(!artifact::may_open(name), "{name}");
    }
}

#[test]
fn a_file_the_flow_made_can_be_saved_as_a_copy_elsewhere() {
    let dir = folder();
    let elsewhere = folder();
    fs::write(dir.path().join("report.pdf"), b"%PDF-1").unwrap();
    let to = elsewhere.path().join("mine.pdf");

    let name = artifact::save_copy(dir.path(), "report.pdf", &to).unwrap();

    assert_eq!(name, "report.pdf");
    assert_eq!(fs::read(&to).unwrap(), b"%PDF-1");
    assert!(
        dir.path().join("report.pdf").exists(),
        "the original stays where it was made"
    );
}

#[test]
fn saving_a_copy_never_takes_a_file_from_outside_the_folder() {
    let dir = folder();
    let outside = folder();
    fs::write(outside.path().join("secret.txt"), b"no").unwrap();
    let to = dir.path().join("copy.txt");

    let said = artifact::save_copy(
        dir.path(),
        &outside.path().join("secret.txt").to_string_lossy(),
        &to,
    );

    assert!(said.unwrap_err().contains("outside"));
    assert!(!to.exists());
}

#[test]
fn saving_a_copy_needs_a_file_name_and_is_not_onto_itself() {
    let dir = folder();
    fs::write(dir.path().join("a.txt"), b"a").unwrap();

    let said = artifact::save_copy(dir.path(), "a.txt", dir.path());
    assert!(said.unwrap_err().contains("file name"));

    let same = artifact::save_copy(dir.path(), "a.txt", &dir.path().join("a.txt"));
    assert!(same.unwrap_err().contains("same file"));
    assert_eq!(fs::read(dir.path().join("a.txt")).unwrap(), b"a");
}
