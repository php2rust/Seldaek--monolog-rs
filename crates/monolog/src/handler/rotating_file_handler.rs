//! `RotatingFileHandler`: a `StreamHandler` on one file per day (or
//! hour, month, year), which removes the oldest files.
//!
//! `getGlobPattern()` can be changed as a subclass would, with
//! [`RotatingFileOptions::glob_pattern`]. Files are found by walking the
//! directory, as PHP does to see through stream wrappers; here only plain
//! paths are walked.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/RotatingFileHandler.php

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::regex::{Pcre, preg_quote};
use php2rs_compatibility_tools::value::Thrown;

use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::{AbstractHandler, Stream, StreamHandler, StreamHandlerOptions};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, utils};

/// `getGlobPattern()` of a subclass: the pattern of the rotated files,
/// from the handler's file name (`$this->filename`).
pub type GlobPattern = fn(filename: &str) -> String;

/// The constructor arguments after `$filename`, with PHP's defaults.
#[derive(Debug, Clone)]
pub struct RotatingFileOptions {
    /// `$maxFiles`: the number of files to keep; 0 keeps all.
    pub max_files: usize,
    /// `$level`, `$bubble`, `$filePermission` and `$useLocking`.
    pub stream: StreamHandlerOptions,
    /// `$dateFormat`: [`RotatingFileHandler::FILE_PER_DAY`].
    pub date_format: String,
    /// `$filenameFormat`: `{filename}-{date}`.
    pub filename_format: String,
    /// `$timezone`: the default time zone when `None`.
    pub timezone: Option<DateTimeZone>,
    /// A subclass's `getGlobPattern()`; `None` is the handler's own.
    pub glob_pattern: Option<GlobPattern>,
}

impl Default for RotatingFileOptions {
    fn default() -> Self {
        Self {
            max_files: 0,
            stream: StreamHandlerOptions {
                level: LevelSpec::Level(Level::Debug),
                ..StreamHandlerOptions::default()
            },
            date_format: RotatingFileHandler::FILE_PER_DAY.to_owned(),
            filename_format: "{filename}-{date}".to_owned(),
            timezone: None,
            glob_pattern: None,
        }
    }
}

#[derive(Debug)]
struct State {
    must_rotate: Option<bool>,
    next_rotation: DateTimeImmutable,
    filename_format: String,
    date_format: String,
}

/// `RotatingFileHandler`: writes to `{filename}-{date}.ext`, a new file
/// for each period, and keeps the newest `maxFiles` files.
#[derive(Debug)]
pub struct RotatingFileHandler {
    stream: StreamHandler,
    filename: String,
    max_files: usize,
    timezone: Option<DateTimeZone>,
    glob_pattern: Option<GlobPattern>,
    state: Mutex<State>,
}

impl RotatingFileHandler {
    /// `FILE_PER_HOUR`.
    pub const FILE_PER_HOUR: &str = "Y-m-d-H";
    /// `FILE_PER_DAY`.
    pub const FILE_PER_DAY: &str = "Y-m-d";
    /// `FILE_PER_MONTH`.
    pub const FILE_PER_MONTH: &str = "Y-m";
    /// `FILE_PER_YEAR`.
    pub const FILE_PER_YEAR: &str = "Y";

    /// `new RotatingFileHandler($filename, $maxFiles)`.
    pub fn new(filename: &str, max_files: usize) -> Result<Self, Thrown> {
        Self::with_options(
            filename,
            RotatingFileOptions {
                max_files,
                ..RotatingFileOptions::default()
            },
        )
    }

    /// `new RotatingFileHandler($filename, ...)`.
    pub fn with_options(filename: &str, options: RotatingFileOptions) -> Result<Self, Thrown> {
        let filename = utils::canonicalize_path(filename);
        check_date_format(&options.date_format)?;
        check_filename_format(&options.filename_format)?;
        let next_rotation = next_rotation(&options.date_format, options.timezone.as_ref())?;
        let url = timed_filename(
            &filename,
            &options.filename_format,
            &options.date_format,
            options.timezone.as_ref(),
        )?;
        let stream = StreamHandler::with_options(Some(Stream::Url(url)), options.stream)?;
        Ok(Self {
            stream,
            filename,
            max_files: options.max_files,
            timezone: options.timezone,
            glob_pattern: options.glob_pattern,
            state: Mutex::new(State {
                must_rotate: None,
                next_rotation,
                filename_format: options.filename_format,
                date_format: options.date_format,
            }),
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        self.stream.handler()
    }

    /// `getUrl()`: the file of the current period.
    pub fn get_url(&self) -> Option<String> {
        self.stream.get_url()
    }

    /// The protected `$nextRotation`: when the next file starts.
    pub fn next_rotation(&self) -> DateTimeImmutable {
        lock(&self.state).next_rotation.clone()
    }

    /// Changes the protected `$nextRotation`, as a subclass may do.
    pub fn set_next_rotation(&self, next_rotation: DateTimeImmutable) {
        lock(&self.state).next_rotation = next_rotation;
    }

    /// Changes the protected `$url`, the file in use, as a subclass may do.
    pub fn set_url(&self, url: &str) {
        self.stream.set_url(Some(url.to_owned()));
    }

    /// `close()`: closes the file, and rotates when a rotation is due.
    pub fn close(&self) -> Result<(), Thrown> {
        self.stream.close()?;
        if lock(&self.state).must_rotate == Some(true) {
            self.rotate()?;
        }
        Ok(())
    }

    /// `reset()`: the processors, then [`Self::close`].
    fn reset_handler(&self) {
        self.handler().reset_processors();
        // reset() cannot fail in PHP either: a close error is dropped
        // as `fclose()`'s warning would be.
        let _ = self.close();
    }

    /// `setFilenameFormat($filenameFormat, $dateFormat)`.
    ///
    /// An `InvalidArgumentException` when the date format is not one of
    /// the `FILE_PER_*` formats (with `/`, `_` or `.` as separators) or
    /// the file name format has no `{date}`.
    pub fn set_filename_format(
        &self,
        filename_format: &str,
        date_format: &str,
    ) -> Result<&Self, Thrown> {
        check_date_format(date_format)?;
        {
            let mut state = lock(&self.state);
            date_format.clone_into(&mut state.date_format);
        }
        check_filename_format(filename_format)?;
        filename_format.clone_into(&mut lock(&self.state).filename_format);
        self.stream.set_url(Some(self.get_timed_filename()?));
        {
            let mut state = lock(&self.state);
            state.next_rotation = next_rotation(&state.date_format, self.timezone.as_ref())?;
        }
        self.close()?;
        Ok(self)
    }

    /// `rotate()`: the file of the new period, then the oldest files
    /// removed (with the directories they leave empty).
    fn rotate(&self) -> Result<(), Thrown> {
        // update filename
        let url = self.get_timed_filename()?;
        self.stream.set_url(Some(url.clone()));
        {
            let mut state = lock(&self.state);
            state.next_rotation = next_rotation(&state.date_format, self.timezone.as_ref())?;
            state.must_rotate = Some(false);
        }

        // skip GC of old logs if files are unlimited
        if self.max_files == 0 {
            return Ok(());
        }
        // On rollover, wait for the first write so the new file counts towards maxFiles.
        if !file_exists(&url) {
            lock(&self.state).must_rotate = Some(true);
            return Ok(());
        }
        let mut log_files = self.find_rotated_files();
        if self.max_files >= log_files.len() {
            // no files to remove
            return Ok(());
        }

        // Sorting the files by name to remove the older ones
        log_files.sort_by(|a, b| b.as_bytes().cmp(a.as_bytes()));
        let base_path = dirname(&self.filename);
        for file in &log_files[self.max_files..] {
            if !is_writable(file) {
                continue;
            }
            // errors are ignored here as removing might fail if two processes
            // are cleaning up/rotating at the same time
            let _ = fs::remove_file(file);
            let mut dir = dirname(file);
            while dir != base_path {
                let empty = fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none());
                if !empty {
                    break;
                }
                let _ = fs::remove_dir(&dir);
                dir = dirname(&dir);
            }
        }
        Ok(())
    }

    /// `getTimedFilename()`.
    fn get_timed_filename(&self) -> Result<String, Thrown> {
        let state = lock(&self.state);
        timed_filename(
            &self.filename,
            &state.filename_format,
            &state.date_format,
            self.timezone.as_ref(),
        )
    }

    /// `getGlobPattern()`.
    #[expect(
        clippy::literal_string_with_formatting_args,
        reason = "PHP's {filename} and {date} placeholders"
    )]
    fn get_glob_pattern(&self) -> String {
        if let Some(glob_pattern) = self.glob_pattern {
            return glob_pattern(&self.filename);
        }
        let (date_format, filename_format) = {
            let state = lock(&self.state);
            (state.date_format.clone(), state.filename_format.clone())
        };
        let info = PathInfo::of(&self.filename);
        let date = utils::strtr(
            date_format.as_bytes(),
            &[
                (b"Y".to_vec(), b"[0-9][0-9][0-9][0-9]".to_vec()),
                (b"y".to_vec(), b"[0-9][0-9]".to_vec()),
                (b"m".to_vec(), b"[0-9][0-9]".to_vec()),
                (b"d".to_vec(), b"[0-9][0-9]".to_vec()),
                (b"H".to_vec(), b"[0-9][0-9]".to_vec()),
            ],
        );
        let glob = format!(
            "{}{}",
            append_directory_separator(&info.dirname),
            filename_format
        );
        let glob = escape_glob(&glob)
            .replace("{filename}", &escape_glob(&info.filename))
            .replace("{date}", &String::from_utf8_lossy(&date));
        match &info.extension {
            Some(extension) => format!("{glob}.{}", escape_glob(extension)),
            None => glob,
        }
    }

    /// `findRotatedFiles()`: the files that match the glob pattern, found
    /// by walking the pattern's directory (and its subdirectories when
    /// the pattern has some). Symbolic links to directories are not
    /// followed, and unreadable directories are skipped.
    fn find_rotated_files(&self) -> Vec<String> {
        let pattern = self.get_glob_pattern();

        // split off the literal directory prefix, so only the subtree the pattern
        // can actually reach has to be walked; characters get_glob_pattern() escaped
        // are part of that prefix
        let literal = literal_prefix(&pattern);
        let (base_dir, relative_pattern) = literal.rfind('/').map_or_else(
            || ("./".to_owned(), pattern.as_str()),
            |position| {
                let base_dir = pattern[..=position]
                    .replace("[*]", "*")
                    .replace("[?]", "?")
                    .replace("[[]", "[");
                (base_dir, &pattern[position + 1..])
            },
        );
        let mut regex = b"#^".to_vec();
        regex.extend(preg_quote(base_dir.as_bytes(), Some(b'#')));
        regex.extend(glob_to_regex(relative_pattern.as_bytes()));
        regex.extend_from_slice(b"$#");
        let Ok(regex) = Pcre::new(&regex) else {
            return Vec::new();
        };
        if !Path::new(&base_dir).is_dir() {
            return Vec::new();
        }

        // walking the subtree is only needed when the pattern itself nests
        let mut paths = Vec::new();
        walk(&base_dir, relative_pattern.contains('/'), &mut paths);
        paths
            .into_iter()
            .filter(|path| regex.is_match(path.as_bytes()) == Ok(true))
            .collect()
    }

    /// `write($record)`: rotates first when the period is over, and after
    /// the first record of a new file.
    fn write_rotating(&self, record: &LogRecord) -> Result<(), Thrown> {
        // on the first record written, if the log is new, we rotate (once per day) after the log has been written so that the new file exists
        let expired = {
            let mut state = lock(&self.state);
            if state.must_rotate.is_none() {
                let url = self.stream.get_url();
                state.must_rotate = Some(url.is_none_or(|url| !file_exists(&url)));
            }
            // if the next rotation is expired, then we rotate immediately
            let expired = state.next_rotation <= *record.datetime.date();
            if expired {
                state.must_rotate = Some(true);
            }
            expired
        };
        if expired {
            self.close()?; // triggers rotation
        }
        self.stream.write_record(record)?;
        if lock(&self.state).must_rotate == Some(true) {
            self.close()?; // triggers rotation
        }
        Ok(())
    }
}

impl Drop for RotatingFileHandler {
    /// `Handler::__destruct()`: closes (and rotates), and drops any
    /// error.
    fn drop(&mut self) {
        let _ = self.close();
    }
}

impl AbstractProcessingHandler for RotatingFileHandler {
    fn base(&self) -> &AbstractHandler {
        self.stream.handler()
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.write_rotating(&record)
    }
}

processing_handler!(RotatingFileHandler, reset = reset_handler);

/// `setDateFormat($dateFormat)`'s check.
fn check_date_format(date_format: &str) -> Result<(), Thrown> {
    let valid = Pcre::new(br"{^[Yy](([/_.-]?m)([/_.-]?d([/_.-]?H)?)?)?$}")
        .is_ok_and(|regex| regex.is_match(date_format.as_bytes()) == Ok(true));
    if valid {
        return Ok(());
    }
    Err(Thrown::new(
        "InvalidArgumentException",
        "Invalid date format - format must be one of RotatingFileHandler::FILE_PER_HOUR (\"Y-m-d-H\"), RotatingFileHandler::FILE_PER_DAY (\"Y-m-d\"), RotatingFileHandler::FILE_PER_MONTH (\"Y-m\") or RotatingFileHandler::FILE_PER_YEAR (\"Y\"), or you can set one of the date formats using slashes, underscores and/or dots instead of dashes.",
        0,
    ))
}

/// `setFilenameFormat()`'s check: the format has a `{date}`.
fn check_filename_format(filename_format: &str) -> Result<(), Thrown> {
    if filename_format.contains("{date}") {
        return Ok(());
    }
    Err(Thrown::new(
        "InvalidArgumentException",
        "Invalid filename format - format must contain at least `{date}`, because otherwise rotating is impossible.",
        0,
    ))
}

/// Makes the wildcards of a literal part of the pattern match only
/// themselves (`escapeGlob($literal)`): else `logs[1]/foo.log` would look
/// for its rotated files in `logs1/`.
fn escape_glob(literal: &str) -> String {
    let mut escaped = String::with_capacity(literal.len());
    for c in literal.chars() {
        if matches!(c, '[' | '*' | '?') {
            escaped.extend(['[', c, ']']);
        } else {
            escaped.push(c);
        }
    }
    escaped
}

/// `preg_match('{^(?:[^*?\[]|\[[*?\[]\])*}', $pattern)`: the pattern up to
/// its first wildcard that is not escaped.
fn literal_prefix(pattern: &str) -> &str {
    let mut end = 0;
    while let Some(position) = pattern[end..].find(['*', '?', '[']) {
        end += position;
        let rest = &pattern[end..];
        if !["[[]", "[*]", "[?]"].iter().any(|&e| rest.starts_with(e)) {
            return &pattern[..end];
        }
        end += "[*]".len();
    }
    pattern
}

/// `file_exists($url)`, for a path or a `file://` URL.
fn file_exists(url: &str) -> bool {
    Path::new(url.strip_prefix("file://").unwrap_or(url)).exists()
}

/// `getNextRotation()`: the start of the next period.
fn next_rotation(
    date_format: &str,
    timezone: Option<&DateTimeZone>,
) -> Result<DateTimeImmutable, Thrown> {
    let error = |error: date::DateError| Thrown::new("Exception", error.to_string(), 0);
    // only the letters matter, whatever separates them, and anything not
    // clearly hourly, monthly or yearly rotates daily
    let units: String = date_format
        .replace('y', "Y")
        .chars()
        .filter(char::is_ascii_alphabetic)
        .collect();
    if units.contains('H') {
        let now = DateTimeImmutable::new("now", timezone).map_err(error)?;
        let hour = now.format("G").parse::<i64>().unwrap_or_default();
        return now.set_time(hour + 1, 0, 0, 0).map_err(error);
    }
    let day = match units.as_str() {
        "Ym" => DateTimeImmutable::new("first day of next month", timezone),
        // php-date does not parse `first day of January next year`
        "Y" => DateTimeImmutable::new("+1 year", timezone).and_then(|date| {
            let year = date.format("Y").parse::<i64>().unwrap_or_default();
            date.set_date(year, 1, 1)
        }),
        _ => DateTimeImmutable::new("tomorrow", timezone),
    };
    day.and_then(|date| date.set_time(0, 0, 0, 0))
        .map_err(error)
}

/// `getTimedFilename()` for these settings.
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "PHP's {filename} and {date} placeholders"
)]
fn timed_filename(
    filename: &str,
    filename_format: &str,
    date_format: &str,
    timezone: Option<&DateTimeZone>,
) -> Result<String, Thrown> {
    let info = PathInfo::of(filename);
    let now = DateTimeImmutable::new("now", timezone)
        .map_err(|error| Thrown::new("Exception", error.to_string(), 0))?;
    let timed = format!(
        "{}{filename_format}",
        append_directory_separator(&info.dirname)
    )
    .replace("{filename}", &info.filename)
    .replace("{date}", &now.format(date_format));
    Ok(info.with_extension(timed))
}

/// What `pathinfo()` gives for a path.
struct PathInfo {
    dirname: String,
    filename: String,
    extension: Option<String>,
}

impl PathInfo {
    /// `pathinfo($path)`.
    fn of(path: &str) -> Self {
        let basename = path.rsplit('/').next().unwrap_or(path);
        let (filename, extension) = basename.rfind('.').map_or_else(
            || (basename.to_owned(), None),
            |position| {
                (
                    basename[..position].to_owned(),
                    Some(basename[position + 1..].to_owned()),
                )
            },
        );
        Self {
            dirname: dirname(path),
            filename,
            extension,
        }
    }

    /// `$path . '.' . $fileInfo['extension']` when there is one.
    fn with_extension(&self, path: String) -> String {
        match &self.extension {
            Some(extension) => format!("{path}.{extension}"),
            None => path,
        }
    }
}

/// `dirname($path)`, for `/` separators.
fn dirname(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => "/".to_owned(),
        Some(position) => {
            let dir = trimmed[..position].trim_end_matches('/');
            if dir.is_empty() {
                "/".to_owned()
            } else {
                dir.to_owned()
            }
        }
        None if path.starts_with('/') => "/".to_owned(),
        None => ".".to_owned(),
    }
}

/// `appendDirectorySeparator($dirName)`: `scheme:` (a wrapper URL with
/// no subdirectory, as `pathinfo()` reduces it) gets both slashes back.
fn append_directory_separator(dir_name: &str) -> String {
    let bytes = dir_name.as_bytes();
    let is_scheme = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes.last() == Some(&b':')
        && bytes[1..bytes.len() - 1]
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'));
    if is_scheme {
        return format!("{dir_name}//");
    }
    format!("{dir_name}/")
}

/// `globToRegex($glob)`: wildcards stop at `/` as glob's do.
fn glob_to_regex(glob: &[u8]) -> Vec<u8> {
    let mut regex = Vec::new();
    let mut i = 0;
    while i < glob.len() {
        let char = glob[i];
        match char {
            b'*' => regex.extend_from_slice(b"[^/]*"),
            b'?' => regex.extend_from_slice(b"[^/]"),
            // a "]" directly after the opening bracket is literal, hence $i + 2
            b'[' if let Some(end) = glob
                .get(i + 2..)
                .and_then(|rest| rest.iter().position(|&b| b == b']'))
                .map(|position| position + i + 2) =>
            {
                let mut class = &glob[i + 1..end];
                regex.push(b'[');
                if let Some(rest) = class.strip_prefix(b"!") {
                    regex.push(b'^');
                    class = rest;
                }
                for &b in class {
                    match b {
                        b'\\' => regex.extend_from_slice(b"\\\\"),
                        b']' => regex.extend_from_slice(b"\\]"),
                        b'^' => regex.extend_from_slice(b"\\^"),
                        _ => regex.push(b),
                    }
                }
                regex.push(b']');
                i = end;
            }
            _ => regex.extend(preg_quote(&[char], Some(b'#'))),
        }
        i += 1;
    }
    regex
}

/// The files under `dir` (with its subdirectories when `recursive`),
/// as `dir` joined with their names.
fn walk(dir: &str, recursive: bool, paths: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        // an unreadable subdirectory skips that subtree
        return;
    };
    let separator = if dir.ends_with('/') { "" } else { "/" };
    for entry in entries.flatten() {
        let path = format!("{dir}{separator}{}", entry.file_name().to_string_lossy());
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if recursive && kind.is_dir() {
            walk(&path, recursive, paths);
        } else if fs::metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
            paths.push(path);
        }
    }
}

/// `is_writable($file)`.
fn is_writable(file: &str) -> bool {
    fs::metadata(file).is_ok_and(|metadata| !metadata.permissions().readonly())
}
