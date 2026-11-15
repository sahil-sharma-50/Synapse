//! File tools for the assistant. Pure and Tauri-free: every function takes the
//! allowed roots, so tests run against a temp directory.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const MAX_TEXT_BYTES: usize = 200_000;
/// Types Windows runs on double-click. Writing one needs the user's confirmation.
pub const RUNNABLE: [&str; 28] = [
    "exe",
    "com",
    "scr",
    "msi",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "wsc",
    "sct",
    "hta",
    "reg",
    "lnk",
    "url",
    "pif",
    "scf",
    "cpl",
    "msc",
    "settingcontent-ms",
    "jar",
    "py",
    "pyw",
];
const OUTSIDE: &str = "I can only create and edit files inside Desktop, Documents and Downloads.";

fn clean(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\")
        .unwrap_or(&text)
        .trim_end_matches('\\')
        .to_owned()
}

fn inside(root: &str, path: &str) -> bool {
    let (root, path) = (root.to_lowercase(), path.to_lowercase());
    path.len() > root.len() && path.starts_with(&root) && path.as_bytes()[root.len()] == b'\\'
}

fn valid_component(part: &str) -> bool {
    !part.is_empty()
        && part != "."
        && part != ".."
        && !part.ends_with(['.', ' '])
        && !part.contains([':', '<', '>', '"', '|', '?', '*', '\0'])
        && !part.chars().any(char::is_control)
        && part.encode_utf16().count() <= 255
}

/// Maps a model-supplied path to a real location inside one of `roots`.
/// Accepts `Desktop/…`-style aliases (the root's folder name) or an absolute
/// path. The deepest existing ancestor is canonicalized, so a junction that
/// leads outside the roots is refused.
pub fn resolve(roots: &[PathBuf], input: &str) -> Result<PathBuf, String> {
    let input = input.trim().replace('/', "\\");
    if input.is_empty() {
        return Err("Name a file or folder inside Desktop, Documents or Downloads.".into());
    }
    let roots: Vec<String> = roots
        .iter()
        .filter_map(|root| root.canonicalize().ok())
        .map(|root| clean(&root))
        .collect();
    let bytes = input.as_bytes();
    let absolute = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\';
    let (base, rest) = if absolute {
        (input[..2].to_owned(), &input[3..])
    } else {
        let (first, rest) = input.split_once('\\').unwrap_or((&input, ""));
        let root = roots
            .iter()
            .find(|root| {
                root.rsplit('\\')
                    .next()
                    .is_some_and(|name| name.eq_ignore_ascii_case(first))
            })
            .ok_or(OUTSIDE)?;
        (root.clone(), rest)
    };
    let parts: Vec<&str> = rest.split('\\').filter(|part| !part.is_empty()).collect();
    if parts.contains(&"..") {
        return Err(OUTSIDE.into());
    }
    if !parts.iter().all(|part| valid_component(part)) {
        return Err(
            "That name contains characters Windows does not allow. Use a plain file or folder name inside Desktop, Documents and Downloads."
                .into(),
        );
    }
    // Canonicalize the deepest ancestor that exists, then re-attach the rest.
    let mut existing = PathBuf::from(format!("{base}\\"));
    let mut remaining = parts.as_slice();
    while let Some((next, tail)) = remaining.split_first() {
        let candidate = existing.join(next);
        if !candidate.exists() {
            // A link whose target is gone reports as missing, yet writing through it would follow it.
            if candidate.symlink_metadata().is_ok() {
                return Err(format!(
                    "{} is a link to a location that no longer exists.",
                    candidate.display()
                ));
            }
            break;
        }
        existing = candidate;
        remaining = tail;
    }
    let mut resolved = PathBuf::from(clean(&existing.canonicalize().map_err(|_| OUTSIDE)?));
    resolved.extend(remaining);
    let text = clean(&resolved);
    if roots.iter().any(|root| root.eq_ignore_ascii_case(&text)) {
        return Err("Name a file or folder inside Desktop, Documents or Downloads, not the folder itself.".into());
    }
    if !roots.iter().any(|root| inside(root, &text)) {
        return Err(OUTSIDE.into());
    }
    Ok(PathBuf::from(text))
}

pub fn create_folder(roots: &[PathBuf], input: &str) -> Result<PathBuf, String> {
    let path = resolve(roots, input)?;
    if path.is_file() {
        return Err(format!("{} is a file, not a folder.", path.display()));
    }
    std::fs::create_dir_all(&path).map_err(|e| format!("Could not create {}: {e}", path.display()))?;
    // Re-resolve: the folder now exists, so this also re-checks containment.
    resolve(roots, &path.to_string_lossy())
}

/// Why writing `path` needs the user's confirmation, if it does. Files the
/// assistant created earlier in the same run may be rewritten freely.
pub fn write_review(path: &Path, created: &HashSet<PathBuf>) -> Option<String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let runnable = path
        .extension()
        .is_some_and(|ext| RUNNABLE.contains(&ext.to_string_lossy().to_lowercase().as_str()));
    if runnable {
        return Some(format!("{name} is a file type Windows can run"));
    }
    let key = |path: &Path| path.to_string_lossy().to_lowercase();
    if path.exists() && !created.iter().any(|made| key(made) == key(path)) {
        return Some(format!("{name} already exists and would be overwritten"));
    }
    None
}

pub fn write_file(roots: &[PathBuf], input: &str, content: &str) -> Result<PathBuf, String> {
    if content.len() > MAX_TEXT_BYTES {
        return Err("That is too much text for one file (the limit is 200 KB).".into());
    }
    let path = resolve(roots, input)?;
    if path.is_dir() {
        return Err(format!(
            "{} is a folder. Give the file a name inside it.",
            path.display()
        ));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }
    // The parent now exists: resolve again so a junction created in between cannot redirect the write.
    let path = resolve(roots, &path.to_string_lossy())?;
    std::fs::write(&path, content).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    if std::fs::read_to_string(&path).ok().as_deref() != Some(content) {
        return Err(format!(
            "{} was written but did not read back correctly.",
            path.display()
        ));
    }
    Ok(path)
}

pub fn read_text_file(roots: &[PathBuf], input: &str) -> Result<String, String> {
    let path = resolve(roots, input)?;
    let size = std::fs::metadata(&path)
        .map_err(|_| format!("{} does not exist.", path.display()))?
        .len();
    if !path.is_file() {
        return Err(format!("{} is not a file.", path.display()));
    }
    if size > MAX_TEXT_BYTES as u64 {
        return Err("That file is too large to read (the limit is 200 KB).".into());
    }
    String::from_utf8(std::fs::read(&path).map_err(|e| e.to_string())?)
        .map_err(|_| "That file is not plain text.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        base: PathBuf,
        roots: Vec<PathBuf>,
    }
    impl Fixture {
        fn new() -> Self {
            let base = std::env::temp_dir().join(format!("synapse-agent-files-{}", crate::ids::new_id()));
            let roots = vec![base.join("Desktop"), base.join("Documents")];
            for root in &roots {
                std::fs::create_dir_all(root).unwrap();
            }
            Self { base, roots }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn resolves_alias_and_absolute_inside_roots() {
        let f = Fixture::new();
        let alias = resolve(&f.roots, "Desktop/testing/index.html").unwrap();
        let absolute = resolve(&f.roots, &f.roots[0].join(r"testing\index.html").to_string_lossy()).unwrap();
        assert_eq!(alias, absolute);
        assert!(alias.ends_with(r"Desktop\testing\index.html"));
        assert_eq!(resolve(&f.roots, r"desktop\testing\index.html").unwrap(), alias);
        assert!(resolve(&f.roots, "Documents/notes.txt")
            .unwrap()
            .ends_with(r"Documents\notes.txt"));
    }

    #[test]
    fn refuses_paths_outside_roots() {
        let f = Fixture::new();
        for outside in [r"Desktop\..\..\Windows\x.txt", r"C:\Windows\x.txt"] {
            let error = resolve(&f.roots, outside).unwrap_err();
            assert!(error.contains("Desktop, Documents and Downloads"), "{outside}: {error}");
        }
        for bad in [
            "Desktop/a.html:stream",
            "",
            "   ",
            "Desktop",
            "Pictures/x.png",
            r"\\server\share\x.txt",
            "Desktop/bad. /x.txt",
            "Desktop/a\0b.txt",
        ] {
            assert!(resolve(&f.roots, bad).is_err(), "{bad:?} should be refused");
        }
        assert!(resolve(&f.roots, &format!("Desktop/{}.txt", "x".repeat(300))).is_err());
    }

    #[test]
    fn refuses_junction_escape() {
        let f = Fixture::new();
        let outside = f.base.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        let link = f.roots[0].join("link");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .is_ok_and(|o| o.status.success());
        if !made {
            eprintln!("skipped: could not create a junction");
            return;
        }
        assert!(resolve(&f.roots, "Desktop/link/x.txt").is_err());
        assert!(write_file(&f.roots, "Desktop/link/x.txt", "x").is_err());
        assert!(!outside.join("x.txt").exists());
        let _ = std::fs::remove_dir(&link);
    }

    #[test]
    fn invalid_names_say_where_files_can_go() {
        let f = Fixture::new();
        let error = resolve(&f.roots, "Desktop/a.html:stream").unwrap_err();
        assert!(error.contains("Desktop, Documents and Downloads"), "{error}");
    }

    #[test]
    fn refuses_dangling_links() {
        let f = Fixture::new();
        let gone = f.base.join("gone");
        std::fs::create_dir_all(&gone).unwrap();
        let link = f.roots[0].join("link");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&gone)
            .output()
            .is_ok_and(|o| o.status.success());
        if !made {
            eprintln!("skipped: could not create a junction");
            return;
        }
        std::fs::remove_dir(&gone).unwrap();
        assert!(!link.exists(), "the junction now dangles");
        assert!(resolve(&f.roots, "Desktop/link/x.txt").is_err());
        assert!(write_file(&f.roots, "Desktop/link/x.txt", "x").is_err());
        assert!(!gone.exists(), "nothing was created at the link's old target");
        let _ = std::fs::remove_dir(&link);
    }

    #[test]
    fn create_folder_is_idempotent_and_nested() {
        let f = Fixture::new();
        let made = create_folder(&f.roots, "Desktop/testing/src").unwrap();
        assert!(made.is_dir());
        assert!(f.roots[0].join("testing").is_dir());
        assert_eq!(create_folder(&f.roots, "Desktop/testing/src").unwrap(), made);
        std::fs::write(f.roots[0].join("file.txt"), "x").unwrap();
        assert!(create_folder(&f.roots, "Desktop/file.txt").is_err());
    }

    #[test]
    fn write_creates_parents_and_reads_back() {
        let f = Fixture::new();
        let page = "<!doctype html>\n<title>Testing</title>\n<p>héllo</p>\n";
        let path = write_file(&f.roots, "Desktop/testing/index.html", page).unwrap();
        assert!(path.is_file());
        assert_eq!(read_text_file(&f.roots, "Desktop/testing/index.html").unwrap(), page);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), page);
    }

    #[test]
    fn write_refuses_oversize_and_directories() {
        let f = Fixture::new();
        assert!(write_file(&f.roots, "Desktop/big.txt", &"x".repeat(MAX_TEXT_BYTES + 1)).is_err());
        assert!(!f.roots[0].join("big.txt").exists());
        assert!(write_file(&f.roots, "Desktop/ok.txt", &"x".repeat(MAX_TEXT_BYTES)).is_ok());
        create_folder(&f.roots, "Desktop/folder").unwrap();
        assert!(write_file(&f.roots, "Desktop/folder", "x").is_err());
    }

    #[test]
    fn read_refuses_oversize_binary_and_missing() {
        let f = Fixture::new();
        std::fs::write(f.roots[0].join("big.txt"), vec![b'x'; MAX_TEXT_BYTES + 1]).unwrap();
        std::fs::write(f.roots[0].join("bin.dat"), [0xff, 0xfe, 0x00, 0x80]).unwrap();
        assert!(read_text_file(&f.roots, "Desktop/big.txt").is_err());
        assert!(read_text_file(&f.roots, "Desktop/bin.dat").is_err());
        assert!(read_text_file(&f.roots, "Desktop/missing.txt").is_err());
    }

    #[test]
    fn review_flags_overwrite_and_runnable_only() {
        let f = Fixture::new();
        let mut created = HashSet::new();
        let page = resolve(&f.roots, "Desktop/index.html").unwrap();
        assert_eq!(write_review(&page, &created), None);
        let page = write_file(&f.roots, "Desktop/index.html", "a").unwrap();
        assert!(write_review(&page, &created).unwrap().contains("overwritten"));
        created.insert(page.clone());
        assert_eq!(write_review(&page, &created), None);
        for runnable in [
            "Desktop/run.bat",
            "Desktop/app.JS",
            "Desktop/tool.py",
            "Desktop/a.pif",
            "Desktop/a.cpl",
            "Desktop/a.pyw",
            "Desktop/a.msc",
            "Desktop/a.scf",
            "Desktop/a.sct",
            "Desktop/a.wsc",
            "Desktop/a.psm1",
            "Desktop/a.settingcontent-ms",
        ] {
            let path = resolve(&f.roots, runnable).unwrap();
            assert!(write_review(&path, &created).unwrap().contains("can run"), "{runnable}");
        }
        for plain in ["Desktop/style.css", "Desktop/data.json", "Desktop/notes.txt"] {
            assert_eq!(
                write_review(&resolve(&f.roots, plain).unwrap(), &created),
                None,
                "{plain}"
            );
        }
    }
}
