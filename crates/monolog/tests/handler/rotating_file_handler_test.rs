//! RotatingFileHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's. `__DIR__.'/Fixtures'` is a temporary
//! directory for each test; `date()` is in UTC, PHP's default time zone.
//!
//! Not ported: the test of a subclass with a `setDateFormat()` of its own
//! (a Rust type cannot override it), and the two tests that register a PHP stream wrapper
//! (`StreamWrapperPassthrough`); php2rs-compatibility-tools has no user stream wrappers.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/RotatingFileHandlerTest.php

use std::fs;
use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::date::{DateError, DateTimeImmutable, DateTimeZone};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, RotatingFileHandler, RotatingFileOptions,
};
use rstest::{fixture, rstest};
use tempfile::TempDir;

use crate::support::{IdentityFormatter, get_record, record};

/// `__DIR__.'/Fixtures'`.
#[fixture]
fn fixtures() -> TempDir {
    tempfile::tempdir().unwrap()
}

fn path(dir: &TempDir, name: &str) -> String {
    format!("{}/{name}", dir.path().display())
}

/// `time()`.
fn now() -> i64 {
    DateTimeImmutable::now().get_timestamp()
}

/// `date($format, $timestamp)`.
fn date_at(format: &str, timestamp: i64) -> String {
    DateTimeImmutable::create_from_timestamp(timestamp)
        .unwrap()
        .format(format)
}

/// `date($format)`.
fn date(format: &str) -> String {
    date_at(format, now())
}

/// `touch($file)`.
fn touch(file: &str) -> String {
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .unwrap();
    file.to_owned()
}

/// `file_exists($file)`.
fn exists(file: &str) -> bool {
    Path::new(file).exists()
}

/// `file_get_contents($file)`.
fn contents(file: &str) -> String {
    fs::read_to_string(file).unwrap()
}

/// `new RotatingFileHandler($filename, $maxFiles)` with the identity
/// formatter.
fn handler(filename: &str, max_files: usize) -> RotatingFileHandler {
    let handler = RotatingFileHandler::new(filename, max_files).unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler
}

/// `new \DateTimeImmutable($boundary, $timezone)`. php-date does not
/// parse `first day of January next year`.
fn boundary_date(boundary: &str, timezone: &DateTimeZone) -> Result<DateTimeImmutable, DateError> {
    if boundary != "first day of January next year" {
        return DateTimeImmutable::new(boundary, Some(timezone));
    }
    let now = DateTimeImmutable::new("now", Some(timezone))?;
    now.set_date(now.format("Y").parse::<i64>().unwrap() + 1, 1, 1)
}

#[rstest]
#[case::auckland_day("Pacific/Auckland", RotatingFileHandler::FILE_PER_DAY, "tomorrow")]
#[case::los_angeles_day("America/Los_Angeles", RotatingFileHandler::FILE_PER_DAY, "tomorrow")]
#[case::auckland_month(
    "Pacific/Auckland",
    RotatingFileHandler::FILE_PER_MONTH,
    "first day of next month"
)]
#[case::los_angeles_month(
    "America/Los_Angeles",
    RotatingFileHandler::FILE_PER_MONTH,
    "first day of next month"
)]
#[case::auckland_year(
    "Pacific/Auckland",
    RotatingFileHandler::FILE_PER_YEAR,
    "first day of January next year"
)]
#[case::los_angeles_year(
    "America/Los_Angeles",
    RotatingFileHandler::FILE_PER_YEAR,
    "first day of January next year"
)]
#[case::auckland_month_without_separator("Pacific/Auckland", "Ym", "first day of next month")]
#[case::los_angeles_short_year("America/Los_Angeles", "y", "first day of January next year")]
fn testInitialRotationUsesTimezone(
    fixtures: TempDir,
    #[case] timezone_name: &str,
    #[case] date_format: &str,
    #[case] boundary: &str,
) {
    let timezone = DateTimeZone::new(timezone_name).unwrap();
    let expected_rotation = boundary_date(boundary, &timezone)
        .unwrap()
        .set_time(0, 0, 0, 0)
        .unwrap();
    let handler = RotatingFileHandler::with_options(
        &path(&fixtures, "foo.rot"),
        RotatingFileOptions {
            date_format: date_format.to_owned(),
            timezone: Some(timezone.clone()),
            ..RotatingFileOptions::default()
        },
    )
    .unwrap();
    let next_rotation = handler.next_rotation();
    let now = DateTimeImmutable::new("now", Some(&timezone)).unwrap();
    assert_eq!(
        (
            timezone_name.to_owned(),
            expected_rotation.get_timestamp(),
            Some(path(
                &fixtures,
                &format!("foo-{}.rot", now.format(date_format))
            )),
        ),
        (
            next_rotation.get_timezone().get_name(),
            next_rotation.get_timestamp(),
            handler.get_url(),
        )
    );
}

#[rstest]
fn testRotationCreatesNewFile(fixtures: TempDir) {
    touch(&path(
        &fixtures,
        &format!("foo-{}.rot", date_at("Y-m-d", now() - 86_400)),
    ));

    let handler = handler(&path(&fixtures, "foo.rot"), 0);
    handler.handle(record()).unwrap();

    let log = path(&fixtures, &format!("foo-{}.rot", date("Y-m-d")));
    assert_eq!((true, "test".to_owned()), (exists(&log), contents(&log)));
}

/// The time callbacks of the data providers: `$ago` periods from now.
#[derive(Debug, Clone, Copy)]
enum Ago {
    Hour,
    Day,
    Month,
    Year,
}

impl Ago {
    fn at(self, ago: i64) -> i64 {
        let now = now();
        match self {
            Self::Hour => now + 3_600 * ago,
            Self::Day => now + 86_400 * ago,
            // gmmktime(0, 0, 0, date('n') + $ago, 1, date('Y'))
            Self::Month => gmmktime(&date("Y"), date("n").parse::<i64>().unwrap() + ago),
            // gmmktime(0, 0, 0, 1, 1, date('Y') + $ago)
            Self::Year => gmmktime(&(date("Y").parse::<i64>().unwrap() + ago).to_string(), 1),
        }
    }
}

/// `gmmktime(0, 0, 0, $month, 1, $year)`.
fn gmmktime(year: &str, month: i64) -> i64 {
    DateTimeImmutable::new("@0", Some(&DateTimeZone::utc()))
        .unwrap()
        .set_date(year.parse().unwrap(), month, 1)
        .unwrap()
        .get_timestamp()
}

#[rstest]
#[case::hour_not_present(true, RotatingFileHandler::FILE_PER_HOUR, Ago::Hour)]
#[case::hour_present(false, RotatingFileHandler::FILE_PER_HOUR, Ago::Hour)]
#[case::day_not_present(true, RotatingFileHandler::FILE_PER_DAY, Ago::Day)]
#[case::day_present(false, RotatingFileHandler::FILE_PER_DAY, Ago::Day)]
#[case::month_not_present(true, RotatingFileHandler::FILE_PER_MONTH, Ago::Month)]
#[case::month_present(false, RotatingFileHandler::FILE_PER_MONTH, Ago::Month)]
#[case::year_not_present(true, RotatingFileHandler::FILE_PER_YEAR, Ago::Year)]
#[case::year_present(false, RotatingFileHandler::FILE_PER_YEAR, Ago::Year)]
fn testRotation(
    fixtures: TempDir,
    #[case] create_file: bool,
    #[case] date_format: &str,
    #[case] time_callback: Ago,
) {
    let old = |ago: i64| {
        touch(&path(
            &fixtures,
            &format!("foo-{}.rot", date_at(date_format, time_callback.at(ago))),
        ))
    };
    let (old1, old2, old3, old4) = (old(-1), old(-2), old(-3), old(-4));

    let log = path(&fixtures, &format!("foo-{}.rot", date(date_format)));
    if create_file {
        touch(&log);
    }

    let handler = handler(&path(&fixtures, "foo.rot"), 2);
    handler
        .set_filename_format("{filename}-{date}", date_format)
        .unwrap();
    handler.handle(record()).unwrap();
    handler.close().unwrap();

    assert_eq!(
        (
            true,
            true,
            create_file,
            create_file,
            create_file,
            "test".to_owned()
        ),
        (
            exists(&log),
            exists(&old1),
            exists(&old2),
            exists(&old3),
            exists(&old4),
            contents(&log),
        )
    );
}

/// `createDeep($file)`.
fn create_deep(file: &str) -> String {
    fs::create_dir_all(Path::new(file).parent().unwrap()).unwrap();
    touch(file)
}

#[rstest]
#[case::hour_not_present(true, "Y/m/d/H", Ago::Hour)]
#[case::hour_present(false, "Y/m/d/H", Ago::Hour)]
#[case::day_not_present(true, "Y/m/d", Ago::Day)]
#[case::day_present(false, "Y/m/d", Ago::Day)]
#[case::month_not_present(true, "Y/m", Ago::Month)]
#[case::month_present(false, "Y/m", Ago::Month)]
#[case::year_not_present(true, "Y", Ago::Year)]
#[case::year_present(false, "Y", Ago::Year)]
fn testRotationWithFolderByDate(
    fixtures: TempDir,
    #[case] create_file: bool,
    #[case] date_format: &str,
    #[case] time_callback: Ago,
) {
    let old = |ago: i64| {
        create_deep(&path(
            &fixtures,
            &format!("{}/foo.rot", date_at(date_format, time_callback.at(ago))),
        ))
    };
    let (old1, old2, old3, old4) = (old(-1), old(-2), old(-3), old(-4));

    let log = path(&fixtures, &format!("{}/foo.rot", date(date_format)));
    if create_file {
        create_deep(&log);
    }

    let handler = handler(&path(&fixtures, "foo.rot"), 2);
    handler
        .set_filename_format("{date}/{filename}", date_format)
        .unwrap();
    handler.handle(record()).unwrap();
    handler.close().unwrap();

    assert_eq!(
        (
            true,
            true,
            create_file,
            create_file,
            create_file,
            "test".to_owned()
        ),
        (
            exists(&log),
            exists(&old1),
            exists(&old2),
            exists(&old3),
            exists(&old4),
            contents(&log),
        )
    );
}

#[rstest]
#[case::per_hour(RotatingFileHandler::FILE_PER_HOUR, true)]
#[case::per_day(RotatingFileHandler::FILE_PER_DAY, true)]
#[case::per_month(RotatingFileHandler::FILE_PER_MONTH, true)]
#[case::per_year(RotatingFileHandler::FILE_PER_YEAR, true)]
#[case::slashes("Y/m/d", true)]
#[case::dots("Y.m.d", true)]
#[case::underscores("Y_m_d", true)]
#[case::no_separators("Ymd", true)]
#[case::mixed_ym_d("Ym/d", true)]
#[case::month_slash("Y/m", true)]
#[case::month_no_separator("Ym", true)]
#[case::month_dot("Y.m", true)]
#[case::month_underscore("Y_m", true)]
#[case::mixed_y_md("Y/md", true)]
#[case::empty("", false)]
#[case::month_first("m-d-Y", false)]
#[case::with_minutes("Y-m-d-H-i", false)]
#[case::with_12_hour("Y-m-d-h-i", false)]
#[case::trailing_dash("Y-", false)]
#[case::month_trailing_dash("Y-m-", false)]
#[case::double_dash("Y--", false)]
#[case::no_year("m-d", false)]
#[case::no_month("Y-d", false)]
fn testAllowOnlyFixedDefinedDateFormats(
    fixtures: TempDir,
    #[case] date_format: &str,
    #[case] valid: bool,
) {
    let handler = RotatingFileHandler::new(&path(&fixtures, "foo.rot"), 2).unwrap();
    let result = handler
        .set_filename_format("{filename}-{date}", date_format)
        .map(|_| ())
        .map_err(|e| {
            (
                e.class.clone(),
                e.message
                    .to_string_lossy()
                    .starts_with("Invalid date format"),
            )
        });
    let expected = if valid {
        Ok(())
    } else {
        Err(("InvalidArgumentException".to_owned(), true))
    };
    assert_eq!(expected, result);
}

#[rstest]
#[case::filename_only("{filename}", false)]
#[case::filename_date("{filename}-{date}", true)]
#[case::date_only("{date}", true)]
#[case::prefix_date("foobar-{date}", true)]
#[case::date_inside("foo-{date}-bar", true)]
#[case::date_suffix("{date}-foobar", true)]
#[case::date_folder("{date}/{filename}", true)]
#[case::no_placeholder("foobar", false)]
fn testDisallowFilenameFormatsWithoutDate(
    fixtures: TempDir,
    #[case] filename_format: &str,
    #[case] valid: bool,
) {
    let handler = RotatingFileHandler::new(&path(&fixtures, "foo.rot"), 2).unwrap();
    let result = handler
        .set_filename_format(filename_format, RotatingFileHandler::FILE_PER_DAY)
        .map(|_| ())
        .map_err(|e| {
            (
                e.class.clone(),
                e.message
                    .to_string_lossy()
                    .starts_with("Invalid filename format"),
            )
        });
    let expected = if valid {
        Ok(())
    } else {
        Err(("InvalidArgumentException".to_owned(), true))
    };
    assert_eq!(expected, result);
}

#[rstest]
#[case::day(RotatingFileHandler::FILE_PER_DAY)]
#[case::month(RotatingFileHandler::FILE_PER_MONTH)]
#[case::year(RotatingFileHandler::FILE_PER_YEAR)]
fn testRotationWhenSimilarFileNamesExist(fixtures: TempDir, #[case] date_format: &str) {
    touch(&path(
        &fixtures,
        &format!("foo-foo-{}.rot", date(date_format)),
    ));
    touch(&path(
        &fixtures,
        &format!("foo-bar-{}.rot", date(date_format)),
    ));

    let log = path(&fixtures, &format!("foo-{}.rot", date(date_format)));

    let handler = handler(&path(&fixtures, "foo.rot"), 2);
    handler
        .set_filename_format("{filename}-{date}", date_format)
        .unwrap();
    handler.handle(record()).unwrap();
    handler.close().unwrap();

    assert!(exists(&log));
}

/// The files `foo-<date>.rot` of 1, 2 and 3 days ago in `dir`.
fn three_old_files(dir: &str, name: &str) -> (String, String, String) {
    let old = |days: i64| {
        touch(&format!(
            "{dir}/{name}-{}.rot",
            date_at("Y-m-d", now() - days * 86_400)
        ))
    };
    (old(1), old(2), old(3))
}

#[cfg(unix)]
#[rstest]
fn testRotationIgnoresUnreadableDirectories(fixtures: TempDir) {
    use std::os::unix::fs::PermissionsExt;

    let unreadable = path(&fixtures, "unreadable");
    fs::create_dir_all(&unreadable).unwrap();
    touch(&format!("{unreadable}/keep.txt"));
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();

    if fs::read_dir(&unreadable).is_ok() {
        // Directory permissions are not enforced for this user.
        fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o777)).unwrap();
        return;
    }

    let (old1, old2, old3) = three_old_files(&path(&fixtures, ""), "foo");
    let log = path(&fixtures, &format!("foo-{}.rot", date("Y-m-d")));

    let handler = handler(&path(&fixtures, "foo.rot"), 2);
    handler.handle(record()).unwrap();
    handler.close().unwrap();
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o777)).unwrap();

    // the unreadable sibling directory must not abort the cleanup, let alone
    // bubble an exception out of the write
    assert_eq!(
        (true, true, false, false),
        (exists(&log), exists(&old1), exists(&old2), exists(&old3))
    );
}

/// A backslash is a directory separator on Windows.
#[cfg(unix)]
#[rstest]
fn testRotationOfFilenameContainingABackslash(fixtures: TempDir) {
    let (old1, old2, old3) = three_old_files(&path(&fixtures, ""), "foo\\bar");
    let log = path(&fixtures, &format!("foo\\bar-{}.rot", date("Y-m-d")));

    let handler = handler(&path(&fixtures, "foo\\bar.rot"), 2);
    handler.handle(record()).unwrap();
    handler.close().unwrap();

    assert_eq!(
        (true, true, false, false),
        (exists(&log), exists(&old1), exists(&old2), exists(&old3))
    );
}

/// The subclass's `getGlobPattern()`.
fn archive_glob_pattern(filename: &str) -> String {
    format!(
        "{}/archive-[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9].rot",
        Path::new(filename).parent().unwrap().display()
    )
}

#[rstest]
fn testCleanupHonoursAGetGlobPatternOverride(fixtures: TempDir) {
    let (archive1, archive2, archive3) = three_old_files(&path(&fixtures, ""), "archive");
    let unrelated = touch(&path(
        &fixtures,
        &format!("foo-{}.rot", date_at("Y-m-d", now() - 4 * 86_400)),
    ));

    let handler = RotatingFileHandler::with_options(
        &path(&fixtures, "foo.rot"),
        RotatingFileOptions {
            max_files: 2,
            glob_pattern: Some(archive_glob_pattern),
            ..RotatingFileOptions::default()
        },
    )
    .unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler.handle(record()).unwrap();
    handler.close().unwrap();

    // the two newest matches of the overridden pattern are kept, the oldest is
    // pruned, and files the overridden pattern does not match are left alone
    assert_eq!(
        (true, true, false, true),
        (
            exists(&archive1),
            exists(&archive2),
            exists(&archive3),
            exists(&unrelated),
        )
    );
}

#[rstest]
fn testCleanupIgnoresMatchingNamesInSubdirectories(fixtures: TempDir) {
    let nested_dir = path(&fixtures, "nested");
    fs::create_dir_all(&nested_dir).unwrap();
    let nested = touch(&format!(
        "{nested_dir}/foo-{}.rot",
        date_at("Y-m-d", now() - 86_400)
    ));
    let (old1, old2, old3) = three_old_files(&path(&fixtures, ""), "foo");

    let handler = handler(&path(&fixtures, "foo.rot"), 2);
    handler.handle(record()).unwrap();
    handler.close().unwrap();

    // a flat pattern must not reach into subdirectories
    assert_eq!(
        (true, true, false, false),
        (exists(&nested), exists(&old1), exists(&old2), exists(&old3))
    );
}

#[rstest]
fn testReuseCurrentFile(fixtures: TempDir) {
    let log = path(&fixtures, &format!("foo-{}.rot", date("Y-m-d")));
    fs::write(&log, "foo").unwrap();
    let handler = handler(&path(&fixtures, "foo.rot"), 0);
    handler.handle(record()).unwrap();
    assert_eq!("footest", contents(&log));
}

/// A handler on `foo.rot` with these options.
fn handler_with(dir: &TempDir, date_format: &str, timezone: DateTimeZone) -> RotatingFileHandler {
    RotatingFileHandler::with_options(
        &path(dir, "foo.rot"),
        RotatingFileOptions {
            date_format: date_format.to_owned(),
            timezone: Some(timezone),
            ..RotatingFileOptions::default()
        },
    )
    .unwrap()
}

/// `$now->setTime((int) $now->format('G') + 1, 0, 0)`.
fn next_hour(now: &DateTimeImmutable) -> i64 {
    let hour: i64 = now.format("G").parse().unwrap();
    now.set_time(hour + 1, 0, 0, 0).unwrap().get_timestamp()
}

/// From 23:00 on the next hour is midnight, which the daily rotation gets
/// right by chance.
fn timezone_before_eleven() -> DateTimeZone {
    let name = if date("G") == "23" { "+01:00" } else { "UTC" };
    DateTimeZone::new(name).unwrap()
}

/// The hour can turn while the handler is set up, so the next hour of either
/// side is accepted.
fn assert_next_rotation_is_the_next_hour(
    timezone: &DateTimeZone,
    set_up: impl FnOnce() -> RotatingFileHandler,
) {
    let now = || DateTimeImmutable::new("now", Some(timezone)).unwrap();
    let before = now();
    let handler = set_up();
    let after = now();
    let next_rotation = handler.next_rotation().get_timestamp();
    assert!([next_hour(&before), next_hour(&after)].contains(&next_rotation));
}

#[rstest]
fn testHourlyRotationIsDueAtTheNextHour(fixtures: TempDir) {
    let timezone = DateTimeZone::utc();
    assert_next_rotation_is_the_next_hour(&timezone, || {
        handler_with(
            &fixtures,
            RotatingFileHandler::FILE_PER_HOUR,
            timezone.clone(),
        )
    });
}

#[rstest]
#[case::no_separators("YmdH")]
#[case::dashes("Y-m-dH")]
#[case::slashes("Y/m/dH")]
#[case::short_year("y-m-d-H")]
fn testOtherHourlyFormatsRotateAtTheNextHour(fixtures: TempDir, #[case] date_format: &str) {
    let timezone = timezone_before_eleven();
    assert_next_rotation_is_the_next_hour(&timezone, || {
        handler_with(&fixtures, date_format, timezone.clone())
    });
}

#[rstest]
fn testChangingToAnHourlyFormatRotatesAtTheNextHour(fixtures: TempDir) {
    let timezone = timezone_before_eleven();
    assert_next_rotation_is_the_next_hour(&timezone, || {
        let handler = handler_with(
            &fixtures,
            RotatingFileHandler::FILE_PER_DAY,
            timezone.clone(),
        );
        handler
            .set_filename_format("{filename}-{date}", RotatingFileHandler::FILE_PER_HOUR)
            .unwrap();
        handler
    });
}

#[rstest]
fn testRotationCountsTheNewFileTowardsMaxFiles(fixtures: TempDir) {
    let old = touch(&path(&fixtures, "foo-2000-01-01.rot"));
    let handler = handler(&path(&fixtures, "foo.rot"), 1);
    handler.set_url(&old);
    handler
        .handle(get_record(Level::Warning, "before"))
        .unwrap();

    handler.set_next_rotation(DateTimeImmutable::new("yesterday", None).unwrap());
    handler.handle(get_record(Level::Warning, "after")).unwrap();

    assert_eq!(
        ("after".to_owned(), false),
        (contents(&handler.get_url().unwrap()), exists(&old))
    );
}

#[rstest]
#[case::directory("logs[1]/foo.rot", "", "logs[1]/foo-%s.rot", "logs1/foo-%s.rot")]
#[case::filename("foo[1].rot", "", "foo[1]-%s.rot", "foo1-%s.rot")]
#[case::extension("foo.r[1]", "", "foo-%s.r[1]", "foo-%s.r1")]
#[case::filename_format("foo.rot", "[1]", "[1]foo-%s.rot", "1foo-%s.rot")]
fn testRotationOfPathContainingGlobCharacters(
    fixtures: TempDir,
    #[case] filename: &str,
    #[case] format_prefix: &str,
    #[case] rotated_file: &str,
    #[case] unrelated_file: &str,
) {
    fs::create_dir(path(&fixtures, "logs[1]")).unwrap();
    fs::create_dir(path(&fixtures, "logs1")).unwrap();
    let file = |format: &str, days_ago: i64| {
        let day = date_at("Y-m-d", now() - days_ago * 86_400);
        path(&fixtures, &format.replace("%s", &day))
    };
    let olds = [1, 2, 3].map(|days_ago| touch(&file(rotated_file, days_ago)));
    let unrelated = [4, 5].map(|days_ago| touch(&file(unrelated_file, days_ago)));

    let handler = RotatingFileHandler::with_options(
        &path(&fixtures, filename),
        RotatingFileOptions {
            max_files: 2,
            filename_format: format!("{format_prefix}{{filename}}-{{date}}"),
            ..RotatingFileOptions::default()
        },
    )
    .unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler.handle(record()).unwrap();
    handler.close().unwrap();

    assert_eq!(
        (true, [true, false, false], [true, true]),
        (
            exists(&file(rotated_file, 0)),
            olds.each_ref().map(|old| exists(old)),
            unrelated.each_ref().map(|file| exists(file)),
        ),
        "a bracket in the path must not match the bare character"
    );
}
