//! `FileWalker` (workbench/services/search/node/fileSearch.ts, ripgrepFileSearch.ts): lists a folder's files with
//! `rg --files`, then applies the query's file pattern, includes and the excludes ripgrep cannot express (sibling
//! clauses, `!` exceptions, absolute patterns).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use files::glob::{self, ExcludeExpression, ExcludeTreeEntry, ExcludeTreeEvaluator, Glob, Options};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use crate::query::{Expression, FolderQuery, Query};
use crate::ripgrep::{self, Cancellation, anchor_glob};

/// `fileSearch.ts` `Engine.search` for one query: reports each matching file as its folder and relative path. Returns
/// whether the result limit was hit.
pub fn search(query: &Query, rg: &Path, cancellation: &Cancellation, on_result: &mut dyn FnMut(&Path, &str)) -> Result<bool, String> {
    let mut walker = FileWalker::new(query);
    for folder_query in &query.folder_queries {
        if cancellation.is_cancelled() || walker.is_limit_hit {
            break;
        }
        walker.folder_traversal(folder_query, rg, cancellation, on_result)?;
    }
    Ok(walker.is_limit_hit)
}

struct FileWalker<'a> {
    query: &'a Query,
    file_pattern: String,
    normalized_file_pattern_lowercase: Option<String>,
    file_glob: Option<Glob>,
    include_pattern: Option<Glob>,
    max_results: Option<usize>,
    result_count: usize,
    is_limit_hit: bool,
    folder_excludes: HashMap<PathBuf, FolderExclude>,
    nested_root_folders: HashMap<PathBuf, Vec<String>>,
}

impl<'a> FileWalker<'a> {
    fn new(query: &'a Query) -> Self {
        let options = Options { ignore_case: query.ignore_glob_case, ..Options::default() };
        let file_pattern = query.file_pattern.clone().unwrap_or_default();
        let normalized_file_pattern_lowercase = (!file_pattern.is_empty() && !query.glob_file_pattern).then(|| prepare_query_lowercase(&file_pattern));
        let mut folder_excludes = HashMap::new();
        let mut nested_root_folders = HashMap::new();
        for folder_query in &query.folder_queries {
            let mut expression = folder_query.exclude_pattern.clone().unwrap_or_default();
            expression.extend(query.exclude_pattern.clone().unwrap_or_default());
            let root = &folder_query.folder;
            let mut nested = Vec::new();
            for other in &query.folder_queries {
                if &other.folder != root && is_equal_or_parent(&other.folder, root, query.ignore_glob_case) {
                    let relative = other.folder.strip_prefix(root).unwrap_or(&other.folder).to_string_lossy().into_owned();
                    expression.insert(relative.clone(), Value::Bool(true));
                    nested.push(relative);
                }
            }
            nested_root_folders.insert(root.clone(), nested);
            folder_excludes.insert(root.clone(), FolderExclude::new(expression, root, query.ignore_glob_case));
        }
        FileWalker {
            query,
            file_glob: (query.glob_file_pattern && !file_pattern.is_empty() && file_pattern != "*").then(|| glob::parse(&file_pattern, options)),
            file_pattern,
            normalized_file_pattern_lowercase,
            include_pattern: query.include_pattern.as_ref().map(|include| glob::parse_expression(include, options)),
            max_results: query.max_results.filter(|max| *max > 0),
            result_count: 0,
            is_limit_hit: false,
            folder_excludes,
            nested_root_folders,
        }
    }

    /// `folderTraversal`: ripgrep does not descend into excluded folders, so a second run lists what `!` exceptions
    /// re-include and skips what the first run reported.
    fn folder_traversal(&mut self, folder_query: &FolderQuery, rg: &Path, cancellation: &Cancellation, on_result: &mut dyn FnMut(&Path, &str)) -> Result<(), String> {
        let exceptions = self.folder_excludes[&folder_query.folder].exceptions().to_vec();
        if exceptions.is_empty() {
            return self.cmd_traversal(folder_query, rg, cancellation, on_result, None, None, None);
        }
        let mut seen_paths = HashSet::new();
        self.cmd_traversal(folder_query, rg, cancellation, on_result, Some(&mut seen_paths), None, None)?;
        if cancellation.is_cancelled() || self.is_limit_hit {
            return Ok(());
        }
        self.cmd_traversal(folder_query, rg, cancellation, on_result, Some(&mut seen_paths), Some(&exceptions), None)
    }

    /// `cmdTraversal`. When ripgrep reports too many symbolic link loops, the folder is listed again without following
    /// symbolic links, skipping `paths_to_skip`: the paths the first run already reported.
    fn cmd_traversal(
        &mut self,
        folder_query: &FolderQuery,
        rg: &Path,
        cancellation: &Cancellation,
        on_result: &mut dyn FnMut(&Path, &str),
        mut seen_paths: Option<&mut HashSet<String>>,
        exclude_exceptions: Option<&[String]>,
        paths_to_skip: Option<&HashSet<String>>,
    ) -> Result<(), String> {
        let root = &folder_query.folder;
        let follows_symlinks = !folder_query.ignore_symlinks;
        let mut reported_paths = HashSet::new();
        let mut report_result = |base: &Path, relative_path: &str| {
            if follows_symlinks {
                reported_paths.insert(relative_path.to_string());
            }
            on_result(base, relative_path)
        };
        let exclude = &self.folder_excludes[root];
        let (args, sibling_clauses) = rg_args(self.query, folder_query, exclude.expression(), exclude_exceptions);
        let reincluded_filter = exclude_exceptions.map(|_| self.exception_run_filter(folder_query));
        let mut relative_files = Vec::new();
        let finished = ripgrep::run(rg, &args, root, cancellation, follows_symlinks, 0, &mut |relative_path| {
            if relative_path.is_empty() || paths_to_skip.is_some_and(|skip| skip.contains(relative_path)) {
                return true;
            }
            if let Some(reincluded) = &reincluded_filter
                && (seen_paths.as_ref().is_some_and(|seen| seen.contains(relative_path)) || !reincluded(relative_path))
            {
                return true;
            }
            if let Some(seen) = seen_paths.as_mut()
                && (exclude_exceptions.is_some() || self.folder_excludes[root].is_excepted(relative_path, None))
            {
                seen.insert(relative_path.to_owned());
            }
            if !sibling_clauses.is_empty() {
                relative_files.push(relative_path.to_owned());
                return true;
            }
            self.match_file(&mut report_result, root, &self.search_path(folder_query, relative_path), relative_path);
            !self.is_limit_hit
        })
        .map_err(|error| error.to_string())?;
        if finished.too_many_symlink_loops && !cancellation.is_cancelled() && !self.is_limit_hit {
            let folder_query = FolderQuery { ignore_symlinks: true, ..folder_query.clone() };
            return self.cmd_traversal(&folder_query, rg, cancellation, on_result, seen_paths, exclude_exceptions, Some(&reported_paths));
        }
        if !finished.got_data && !finished.stderr.is_empty() && rg_error_message_for_display(&finished.stderr).is_some() {
            return Err(format!("command failed: {}", finished.stderr));
        }
        if self.query.exists && exclude_exceptions.is_none() && finished.success {
            self.is_limit_hit = true;
        }
        if !sibling_clauses.is_empty() {
            self.match_directory_tree(folder_query, &relative_files, on_result);
        }
        Ok(())
    }

    /// `createExceptionRunFilter`: an exception run passes no includes to ripgrep and skips nested workspace folders here.
    fn exception_run_filter(&self, folder_query: &FolderQuery) -> impl Fn(&str) -> bool + use<> {
        let exclude = self.folder_excludes[&folder_query.folder].clone();
        let include = match (&self.query.include_pattern, &folder_query.include_pattern) {
            (None, None) => None,
            (global, folder) => {
                let mut expression = global.clone().unwrap_or_default();
                expression.extend(folder.clone().unwrap_or_default());
                Some(glob::parse_expression(&expression, Options { ignore_case: self.query.ignore_glob_case, ..Options::default() }))
            }
        };
        let nested = self.nested_root_folders[&folder_query.folder].clone();
        let ignore_case = self.query.ignore_glob_case;
        move |relative_path| {
            exclude.is_excepted(relative_path, None)
                && include.as_ref().is_none_or(|include| include.matches(relative_path, Some(basename(relative_path)), None).is_some())
                && !nested.iter().any(|folder| is_equal_or_parent(Path::new(relative_path), Path::new(folder), ignore_case))
        }
    }

    /// `addDirectoryEntries` and `matchDirectoryTree`: sibling clauses need each file's siblings, so the listing is
    /// gathered into a tree and walked once ripgrep is done.
    fn match_directory_tree(&mut self, folder_query: &FolderQuery, relative_files: &[String], on_result: &mut dyn FnMut(&Path, &str)) {
        let root = &folder_query.folder;
        let ignore_case = self.query.ignore_glob_case;
        if !self.file_pattern.is_empty()
            && let Some(exact) = relative_files.iter().find(|file| strings_equal(file, &self.file_pattern, ignore_case))
        {
            self.match_file(on_result, root, &self.search_path(folder_query, exact), exact);
        }
        let mut path_to_entries: HashMap<String, Vec<String>> = HashMap::new();
        path_to_entries.insert(".".to_string(), Vec::new());
        for relative_path in relative_files {
            add_entry(&mut path_to_entries, relative_path);
        }
        self.match_directory(folder_query, &path_to_entries, ".", false, on_result);
    }

    fn match_directory(&mut self, folder_query: &FolderQuery, tree: &HashMap<String, Vec<String>>, directory: &str, is_parent_excluded: bool, on_result: &mut dyn FnMut(&Path, &str)) {
        let entries = &tree[directory];
        let basenames: HashSet<&str> = entries.iter().map(|entry| basename(entry)).collect();
        let has_sibling = |name: &str| basenames.contains(name);
        let ignore_case = self.query.ignore_glob_case;
        for relative_path in entries {
            let name = basename(relative_path);
            let sub = tree.contains_key(relative_path.as_str());
            let exclude = &self.folder_excludes[&folder_query.folder];
            let evaluation = glob::evaluate_exclude_tree_entry(
                exclude,
                &ExcludeTreeEntry {
                    path: relative_path,
                    basename: Some(name),
                    is_directory: sub,
                    is_parent_excluded,
                    is_hidden: false,
                    // A file the user typed by name is reported even when a sibling clause excludes it.
                    has_sibling: (!strings_equal(&self.file_pattern, name, ignore_case)).then_some(&has_sibling as &dyn Fn(&str) -> bool),
                },
            );
            if !evaluation.is_visited {
                continue;
            }
            if sub {
                self.match_directory(folder_query, tree, relative_path, evaluation.is_excluded, on_result);
            } else if !strings_equal(relative_path, &self.file_pattern, ignore_case) {
                self.match_file(on_result, &folder_query.folder, &self.search_path(folder_query, relative_path), relative_path);
            }
            if self.is_limit_hit {
                break;
            }
        }
    }

    fn match_file(&mut self, on_result: &mut dyn FnMut(&Path, &str), base: &Path, search_path: &str, relative_path: &str) {
        let included = self.include_pattern.as_ref().is_none_or(|include| include.matches(relative_path, Some(basename(relative_path)), None).is_some());
        if !self.is_file_match(search_path) || !included {
            return;
        }
        self.result_count += 1;
        if self.query.exists || self.max_results.is_some_and(|max| self.result_count > max) {
            self.is_limit_hit = true;
        }
        if !self.is_limit_hit {
            on_result(base, relative_path);
        }
    }

    /// `isFileMatch` with `isFilePatternMatch`: a fuzzy query by default, a glob for `findFiles2`.
    fn is_file_match(&self, search_path: &str) -> bool {
        if self.file_pattern.is_empty() || self.file_pattern == "*" {
            return true;
        }
        match &self.normalized_file_pattern_lowercase {
            // Normalize only the fuzzy comparison. Linux paths must round-trip exactly.
            Some(query) if !search_path.is_ascii() => fuzzy_contains(&search_path.nfc().collect::<String>(), query),
            Some(query) => fuzzy_contains(search_path, query),
            None => self.file_glob.as_ref().is_some_and(|glob| glob.matches(search_path, None, None).is_some()),
        }
    }

    /// `getSearchPath`: with several folders the folder name leads, so patterns can tell `a/package.json` from `b/package.json`.
    fn search_path<'p>(&self, folder_query: &FolderQuery, relative_path: &'p str) -> Cow<'p, str> {
        match &folder_query.folder_name {
            Some(name) => Cow::Owned(format!("{name}/{relative_path}")),
            None => Cow::Borrowed(relative_path),
        }
    }
}

fn add_entry(tree: &mut HashMap<String, Vec<String>>, relative_path: &str) {
    let directory = match relative_path.rfind('/') {
        Some(slash) => relative_path[..slash].to_string(),
        None => ".".to_string(),
    };
    if !tree.contains_key(&directory) {
        tree.insert(directory.clone(), Vec::new());
        add_entry(tree, &directory);
    }
    tree.get_mut(&directory).expect("inserted above").push(relative_path.to_string());
}

/// `getRgArgs` (ripgrepFileSearch.ts) and the sibling clauses ripgrep cannot evaluate.
fn rg_args(query: &Query, folder_query: &FolderQuery, exclude: &Expression, exclude_exceptions: Option<&[String]>) -> (Vec<String>, Expression) {
    let mut args: Vec<String> = ["--files", "--null", "--hidden", "--case-sensitive", "--no-require-git"].map(String::from).to_vec();
    if query.ignore_glob_case {
        args.extend(["--glob-case-insensitive", "--ignore-file-case-insensitive"].map(String::from));
    }
    let mut push_glob = |glob: String| {
        args.extend(["-g".to_string(), glob]);
    };
    let mut sibling_clauses = Expression::new();
    match exclude_exceptions {
        Some(exceptions) => ripgrep::exclude_exception_globs(exceptions, query.ignore_glob_case).into_iter().for_each(&mut push_glob),
        None => {
            let mut include = query.include_pattern.clone().unwrap_or_default();
            include.extend(folder_query.include_pattern.clone().unwrap_or_default());
            for (key, value) in &include {
                if *value == true && !key.is_empty() {
                    push_glob(anchor_glob(&rg_glob_key(key)));
                }
            }
            for (key, value) in glob::without_exclude_exceptions(exclude) {
                if key.is_empty() {
                    continue;
                }
                let key = rg_glob_key(&key);
                if value == true {
                    push_glob(format!("!{}", anchor_glob(&key)));
                } else if value.get("when").is_some() {
                    sibling_clauses.insert(key, value);
                }
            }
        }
    }
    if exclude_exceptions.is_some() || folder_query.disregard_ignore_files {
        args.push("--no-ignore".into());
    } else if folder_query.disregard_parent_ignore_files {
        args.push("--no-ignore-parent".into());
    }
    if !folder_query.ignore_symlinks {
        args.push("--follow".into());
    }
    if query.exists && exclude_exceptions.is_none() {
        args.push("--quiet".into());
    }
    args.push("--no-config".into());
    if folder_query.disregard_global_ignore_files {
        args.push("--no-ignore-global".into());
    }
    (args, sibling_clauses)
}

/// `globExprsToRgGlobs` without a folder: trailing slashes trimmed, backslashes made slashes.
fn rg_glob_key(key: &str) -> String {
    key.trim_end_matches(['\\', '/']).replace('\\', "/")
}

/// `AbsoluteAndRelativeParsedExpression`: absolute patterns match the full path, the rest the folder-relative one.
#[derive(Clone)]
struct FolderExclude {
    expression: Expression,
    root: PathBuf,
    absolute: Option<Glob>,
    relative: Option<ExcludeExpression>,
}

impl FolderExclude {
    fn new(expression: Expression, root: &Path, ignore_case: bool) -> Self {
        let mut absolute = Expression::new();
        let mut relative = Expression::new();
        for (key, value) in &expression {
            if is_truthy(value) {
                let target = if key.starts_with('/') { &mut absolute } else { &mut relative };
                target.insert(key.clone(), value.clone());
            }
        }
        let options = Options { trim_for_exclusions: true, ignore_case };
        FolderExclude {
            root: root.to_path_buf(),
            absolute: (!absolute.is_empty()).then(|| glob::parse_expression(&absolute, options)),
            relative: (!relative.is_empty()).then(|| glob::parse_exclude_expression(&relative, options)),
            expression,
        }
    }

    fn expression(&self) -> &Expression {
        &self.expression
    }

    fn exceptions(&self) -> &[String] {
        self.relative.as_ref().map(|relative| relative.exceptions.as_slice()).unwrap_or_default()
    }
}

impl ExcludeTreeEvaluator for FolderExclude {
    fn matches_exclude(&self, path: &str, basename: Option<&str>, has_sibling: Option<&dyn Fn(&str) -> bool>) -> bool {
        self.relative.as_ref().is_some_and(|relative| relative.matches_exclude(path, basename, has_sibling))
            || self.absolute.as_ref().is_some_and(|absolute| absolute.matches(&self.root.join(path).to_string_lossy(), basename, has_sibling).is_some())
    }

    fn is_excepted(&self, path: &str, basename: Option<&str>) -> bool {
        self.relative.as_ref().is_some_and(|relative| relative.is_excepted(path, basename))
    }

    fn could_exception_match_beneath(&self, folder_path: &str) -> bool {
        self.relative.as_ref().is_some_and(|relative| relative.could_exception_match_beneath(folder_path))
    }
}

/// JavaScript truthiness of an expression value: `false`, `null`, `0` and `""` turn a pattern off.
fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        _ => true,
    }
}

/// `rgErrorMsgForDisplay` (fileSearch.ts): stderr that means the search failed, not a warning.
fn rg_error_message_for_display(message: &str) -> Option<String> {
    let lines: Vec<&str> = message.trim().split('\n').collect();
    let first = lines[0].trim();
    let upper_first = |text: &str| {
        let mut chars = text.chars();
        chars.next().map(|first| first.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
    };
    if first.starts_with("Error parsing regex") || first.starts_with("Literal ") && first != "Literal '\\n' not allowed." {
        return Some(first.to_string());
    }
    if first.starts_with("regex parse error") {
        return Some(upper_first(lines[lines.len() - 1].trim()));
    }
    if first.starts_with("error parsing glob") || first.starts_with("unsupported encoding") {
        return Some(upper_first(first));
    }
    (first == "Literal '\\n' not allowed.").then(|| "Literal '\\n' currently not supported".to_string())
}

/// `prepareQuery(...).normalizedLowercase`: quotes, wildcards, whitespace, ellipses and a trailing `#` dropped.
fn prepare_query_lowercase(original: &str) -> String {
    let mut normalized: String = original.replace('\\', "/").chars().filter(|char| !matches!(char, '*' | '\u{2026}' | '"') && !char.is_whitespace()).collect();
    if normalized.chars().count() > 1 && normalized.ends_with('#') {
        normalized.pop();
    }
    normalized.nfc().collect::<String>().to_lowercase()
}

/// `strings.fuzzyContains`: the query's characters appear in the target in order.
pub fn fuzzy_contains(target: &str, query: &str) -> bool {
    if target.is_empty() || query.is_empty() {
        return false;
    }
    // Without a lowercase copy of each path: Quick Open runs this over every workspace file per keystroke.
    if target.is_ascii() && query.is_ascii() {
        let mut target = target.bytes();
        return query.bytes().all(|byte| target.any(|candidate| candidate.eq_ignore_ascii_case(&byte)));
    }
    let mut target = target.chars().flat_map(char::to_lowercase);
    query.chars().flat_map(char::to_lowercase).all(|char| target.any(|candidate| candidate == char))
}

fn strings_equal(a: &str, b: &str, ignore_case: bool) -> bool {
    if ignore_case { a.to_lowercase() == b.to_lowercase() } else { a == b }
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `extpath.isEqualOrParent`.
fn is_equal_or_parent(path: &Path, candidate: &Path, ignore_case: bool) -> bool {
    if ignore_case {
        let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
        return lower(path).starts_with(lower(candidate));
    }
    path.starts_with(candidate)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn expression(value: Value) -> Expression {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn rg_args_anchor_includes_and_excludes_and_keep_sibling_clauses() {
        let query = Query { include_pattern: Some(expression(json!({ "src/**": true, "**/*.ts": true }))), ..Query::default() };
        let folder = FolderQuery { folder: "/w".into(), ..FolderQuery::default() };
        let exclude = expression(json!({ "**/node_modules": true, "out/": true, "**/*.js": { "when": "$(basename).ts" }, "!keep": true, "off": false }));
        let (args, siblings) = rg_args(&query, &folder, &exclude, None);
        assert_eq!(
            args,
            [
                "--files", "--null", "--hidden", "--case-sensitive", "--no-require-git", "-g", "/src/**", "-g", "**/*.ts", "-g", "!**/node_modules", "-g",
                "!/out", "--follow", "--no-config"
            ]
        );
        assert_eq!(siblings, expression(json!({ "**/*.js": { "when": "$(basename).ts" } })));
    }

    #[test]
    fn rg_args_of_an_exception_run_skip_ignore_files() {
        let folder = FolderQuery { folder: "/w".into(), ignore_symlinks: true, ..FolderQuery::default() };
        let (args, _) = rg_args(&Query::default(), &folder, &Expression::new(), Some(&["**/keep".to_string()]));
        assert_eq!(args[5..], ["-g", "**/keep", "-g", "**/keep/**", "-g", "!**/.git", "-g", "!**/.svn", "-g", "!**/.hg", "-g", "!**/.jj", "--no-ignore", "--no-config"]);
    }

    #[test]
    fn fuzzy_file_pattern() {
        assert!(fuzzy_contains("src/vs/main.ts", "svmain"));
        assert!(!fuzzy_contains("src/main.ts", "mainx"));
        assert_eq!(prepare_query_lowercase("Ma*in \"x\"#"), "mainx");
    }

    #[test]
    fn too_many_symlink_loops_list_the_folder_again_without_following_them() {
        let lines = |paths: &[&str]| paths.iter().map(|path| path.to_string()).collect::<Vec<_>>();
        let folder = ripgrep::rg_with_symlink_loops("file-search-loops", &lines(&["a.txt", "b.txt"]), &lines(&["a.txt", "b.txt", "c.txt"]));
        let query = Query { folder_queries: vec![FolderQuery { folder: folder.clone(), ..FolderQuery::default() }], ..Query::default() };
        let mut found = Vec::new();
        search(&query, &folder.join("rg"), &Cancellation::default(), &mut |_, path| found.push(path.to_string())).unwrap();
        assert_eq!(found, ["a.txt", "b.txt", "c.txt"]);
    }

    #[test]
    fn linux_paths_round_trip_through_file_and_fuzzy_search() {
        let folder = std::env::temp_dir().join(format!("search-linux-paths-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let names = ["cafe\u{301}.txt", "café.txt", "line\nbreak.txt"];
        for name in names {
            std::fs::write(folder.join(name), "").unwrap();
        }
        let mut query = Query { folder_queries: vec![FolderQuery { folder: folder.clone(), ..FolderQuery::default() }], ..Query::default() };
        for (pattern, glob, expected) in [("", false, &names[..]), ("café", false, &names[..2]), ("café.txt", true, &names[1..2])] {
            query.file_pattern = Some(pattern.into());
            query.glob_file_pattern = glob;
            let mut found = Vec::new();
            search(&query, Path::new("rg"), &Cancellation::default(), &mut |_, path| found.push(path.to_owned())).unwrap();
            found.sort();
            assert_eq!(found, expected);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn directory_tree_adds_parent_folders() {
        let mut tree = HashMap::new();
        tree.insert(".".to_string(), Vec::new());
        add_entry(&mut tree, "a/b/c.ts");
        add_entry(&mut tree, "d.ts");
        assert_eq!(tree["."], ["a", "d.ts"]);
        assert_eq!(tree["a"], ["a/b"]);
        assert_eq!(tree["a/b"], ["a/b/c.ts"]);
    }
}
