use mcp_repo_mind::git::{FileDiff, FileStatus, Hunk, parse_diff};

fn hunk(old_start: usize, old_lines: usize, new_start: usize, new_lines: usize) -> Hunk {
    Hunk {
        old_start,
        old_lines,
        new_start,
        new_lines,
    }
}

fn only(text: &str) -> FileDiff {
    let mut files = parse_diff(text);
    assert_eq!(files.len(), 1, "{files:?}");
    files.remove(0)
}

#[test]
fn hunk_headers_give_old_and_new_line_ranges() {
    let text = "\
diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -2 +2 @@ pub fn a() {
-    1
+    10
@@ -5,0 +6,2 @@ pub fn b() {
+    let x = 1;
+    let y = 2;
@@ -9,3 +11,0 @@
-gone 1
-gone 2
-gone 3
";
    let file = only(text);
    assert_eq!(file.path, "src/lib.rs");
    assert_eq!(file.status, FileStatus::Modified);
    assert_eq!(file.before_path(), "src/lib.rs");
    assert!(!file.binary);
    assert_eq!(
        file.hunks,
        vec![hunk(2, 1, 2, 1), hunk(5, 0, 6, 2), hunk(9, 3, 11, 0)]
    );
    assert_eq!((file.added_lines(), file.removed_lines()), (3, 4));
    assert_eq!(file.new_ranges(), vec![(2, 2), (6, 7)]);
    assert_eq!(file.old_ranges(), vec![(2, 2), (9, 11)]);
}

#[test]
fn added_deleted_and_renamed_files() {
    let text = "\
diff --git a/new.py b/new.py
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/new.py
@@ -0,0 +1,2 @@
+def f():
+    pass
diff --git a/old.py b/old.py
deleted file mode 100644
index 4444444..0000000
--- a/old.py
+++ /dev/null
@@ -1 +0,0 @@
-x = 1
diff --git a/before.go b/after.go
similarity 90%
rename from before.go
rename to after.go
index 5555555..6666666 100644
--- a/before.go
+++ b/after.go
@@ -3 +3 @@ package main
-func A() {}
+func B() {}
diff --git a/same.rs b/moved/same.rs
similarity 100%
rename from same.rs
rename to moved/same.rs
";
    let files = parse_diff(text);
    let summary: Vec<(FileStatus, &str, &str, usize, usize)> = files
        .iter()
        .map(|f| {
            (
                f.status,
                f.path.as_str(),
                f.before_path(),
                f.added_lines(),
                f.removed_lines(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (FileStatus::Added, "new.py", "new.py", 2, 0),
            (FileStatus::Deleted, "old.py", "old.py", 0, 1),
            (FileStatus::Renamed, "after.go", "before.go", 1, 1),
            (FileStatus::Renamed, "moved/same.rs", "same.rs", 0, 0),
        ]
    );
    assert_eq!(files[0].old_ranges(), Vec::<(usize, usize)>::new());
    assert_eq!(files[1].new_ranges(), Vec::<(usize, usize)>::new());
    assert_eq!(FileStatus::Renamed.code(), 'R');
}

#[test]
fn binary_and_mode_only_changes_use_the_diff_git_line() {
    let text = "\
diff --git a/assets/logo one.png b/assets/logo one.png
index 7777777..8888888 100644
Binary files a/assets/logo one.png and b/assets/logo one.png differ
diff --git a/run.sh b/run.sh
old mode 100644
new mode 100755
diff --git a/data.bin b/data.bin
new file mode 100644
index 0000000..9999999
Binary files /dev/null and b/data.bin differ
";
    let files = parse_diff(text);
    assert_eq!(files.len(), 3);
    assert_eq!(
        (files[0].path.as_str(), files[0].status, files[0].binary),
        ("assets/logo one.png", FileStatus::Modified, true)
    );
    assert_eq!(
        (files[1].path.as_str(), files[1].status, files[1].binary),
        ("run.sh", FileStatus::Modified, false)
    );
    assert!(files[1].hunks.is_empty());
    assert_eq!(
        (files[2].path.as_str(), files[2].status, files[2].binary),
        ("data.bin", FileStatus::Added, true)
    );
}

#[test]
fn spaces_quotes_and_non_ascii_paths() {
    let text = "\
diff --git a/my file.txt b/my file.txt
index 1111111..2222222 100644
--- a/my file.txt\t
+++ b/my file.txt\t
@@ -1 +1 @@
-a
+b
diff --git \"a/tab\\there.rs\" \"b/tab\\there.rs\"
index 1111111..2222222 100644
--- \"a/tab\\there.rs\"
+++ \"b/tab\\there.rs\"
@@ -1 +1 @@
-a
+b
diff --git a/zażółć.py b/zażółć.py
index 1111111..2222222 100644
--- a/zażółć.py
+++ b/zażółć.py
@@ -1 +1 @@
-a
+b
diff --git \"a/caf\\303\\251.go\" \"b/caf\\303\\251.go\"
index 1111111..2222222 100644
Binary files \"a/caf\\303\\251.go\" and \"b/caf\\303\\251.go\" differ
";
    let paths: Vec<String> = parse_diff(text).into_iter().map(|f| f.path).collect();
    assert_eq!(
        paths,
        vec!["my file.txt", "tab\there.rs", "zażółć.py", "café.go"]
    );
}

#[test]
fn content_lines_that_look_like_headers_are_ignored() {
    let text = "\
diff --git a/notes.md b/notes.md
index 1111111..2222222 100644
--- a/notes.md
+++ b/notes.md
@@ -4 +4,2 @@
--- a/not-a-header
+++ b/still-content
+rename to nowhere
\\ No newline at end of file
";
    let file = only(text);
    assert_eq!(file.path, "notes.md");
    assert_eq!(file.status, FileStatus::Modified);
    assert_eq!(file.hunks, vec![hunk(4, 1, 4, 2)]);
}

#[test]
fn empty_and_garbage_input_yield_nothing() {
    assert!(parse_diff("").is_empty());
    assert!(parse_diff("warning: something\n@@ -1 +1 @@\n").is_empty());
}
