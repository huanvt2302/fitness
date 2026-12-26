//! Writes the fitness part of an export into a folder.

use std::{
    collections::HashMap,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

use serde::Serialize;
use sqlx::SqliteConnection;
use uuid::Uuid;

use super::{
    check::Points,
    format::{ActivityRow, Archive, Manifest},
    gpx::{self, Point},
    photo_name, route_name,
};
use crate::{CoreError, jpeg, quick_log, text};

const README: &str = "\
FitnessCircle

This file holds your fitness records. It is private: it shows where you ran and your health data, and it is not
protected by a password. Keep it in a safe place and do not send it to others.

To restore it, open FitnessCircle, choose Settings, Your data, Restore from a file, and choose this ZIP file
unchanged.

fitness/data.json       everything except the points of routes, also what the AI coach has: height, weight,
                        plan and reviews
fitness/routes/         one GPX file for each run
fitness/photos/         the photos of your workouts
fitness/activities.csv  your workouts for a spreadsheet
fitness/sets.csv        your gym sets for a spreadsheet
social/                 your profile, posts and pictures, if you asked for them. They cannot be restored.

Not included: an activity that was still open, planned reminders (they are made again), the connection to Health
Connect, the consent to the AI coach, sign-in data, copies of other people's posts, posts that were not sent yet, and the language and theme.

----

Tệp này chứa dữ liệu tập luyện của bạn. Đây là dữ liệu riêng tư: tệp cho thấy nơi bạn chạy và dữ liệu sức khỏe,
và không có mật khẩu bảo vệ. Hãy cất ở nơi an toàn và đừng gửi cho người khác.

Để khôi phục, hãy mở FitnessCircle, vào Cài đặt, Dữ liệu của bạn, Khôi phục từ tệp, rồi chọn chính tệp ZIP này
khi chưa bị sửa.

fitness/data.json       mọi thứ trừ các điểm của đường chạy, gồm cả phần của AI coach: chiều cao, cân nặng,
                        lịch tập và nhận xét
fitness/routes/         mỗi buổi chạy một tệp GPX
fitness/photos/         ảnh của các buổi tập
fitness/activities.csv  các buổi tập, dùng cho bảng tính
fitness/sets.csv        các hiệp tập gym, dùng cho bảng tính
social/                 hồ sơ, bài đăng và ảnh của bạn, nếu bạn đã chọn. Phần này không khôi phục được.

Không có trong tệp: hoạt động còn đang mở, lời nhắc đã lên lịch (sẽ được tạo lại), kết nối với Health Connect,
sự đồng ý dùng AI coach, dữ liệu đăng nhập, bản sao bài đăng của người khác, bài chưa gửi, ngôn ngữ và giao diện.
";

pub fn json(path: &Path, value: &impl Serialize) -> Result<(), CoreError> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| CoreError::Corrupt("export"))?;
    Ok(std::fs::write(path, bytes)?)
}

/// The points of all runs, one file for each. Answers with the number of points that a restore can read.
pub async fn routes(
    connection: &mut SqliteConnection,
    folder: &Path,
    activities: &[ActivityRow],
    stop: impl Fn() -> Result<(), CoreError>,
) -> Result<Points, CoreError> {
    let mut points = Points::new();
    for run in activities.iter().filter(|activity| activity.has_route()) {
        stop()?;
        if let Some(count) = route(connection, &folder.join(route_name(run.id)), run.id).await? {
            points.insert(run.id, count);
        }
    }
    Ok(points)
}

/// The photos of quick logs, one file for each. One that no restore would accept is left out.
pub async fn photos(
    connection: &mut SqliteConnection,
    folder: &Path,
    activities: &mut [ActivityRow],
    stop: impl Fn() -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    for activity in activities {
        let Some(photo) = &activity.photo else { continue };
        stop()?;
        let bytes = quick_log::jpeg(connection, photo.id).await?;
        if jpeg::plain_size(&bytes) == Some((photo.width, photo.height)) {
            std::fs::write(folder.join(photo_name(photo.id)), bytes)?;
        } else {
            activity.photo = None;
        }
    }
    Ok(())
}

/// `None` when a point cannot be written, for example because of a time after the year 9999.
async fn route(connection: &mut SqliteConnection, path: &Path, run: Uuid) -> Result<Option<u32>, CoreError> {
    type Row = (i64, i64, f64, f64, Option<f64>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT segment, recorded_at_ms, latitude, longitude, altitude_m FROM route_points
         WHERE session_id = ?1 ORDER BY seq",
    )
    .bind(run.to_string())
    .fetch_all(connection)
    .await?;
    let years = -62_135_596_800_000..=jiff::Timestamp::MAX.as_millisecond();
    if rows.iter().any(|row| !years.contains(&row.1)) {
        return Ok(None);
    }
    let mut writer = gpx::Writer::new(BufWriter::new(File::create(path)?))?;
    for (segment, recorded_at_ms, latitude, longitude, altitude_m) in &rows {
        writer.add(&Point {
            segment: *segment,
            recorded_at_ms: *recorded_at_ms,
            latitude: *latitude,
            longitude: *longitude,
            altitude_m: *altitude_m,
        })?;
    }
    writer.finish()?;
    Ok(Some(super::format::count(rows.len())))
}

pub fn fitness(
    folder: &Path,
    manifest: &Manifest,
    archive: &Archive,
    exercise_names: &HashMap<Uuid, String>,
) -> Result<(), CoreError> {
    std::fs::write(folder.join("README.txt"), README)?;
    json(&folder.join("manifest.json"), manifest)?;
    json(&folder.join("fitness/data.json"), archive)?;
    activities_csv(&folder.join("fitness/activities.csv"), &archive.activities)?;
    sets_csv(&folder.join("fitness/sets.csv"), &archive.activities, exercise_names)
}

/// One cell of a table. A spreadsheet must not run a text as a formula.
fn cell(text: &str) -> String {
    let guard = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
    if guard.is_empty() && !text.contains([',', '"', '\n', '\r']) {
        return text.to_owned();
    }
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

fn table(path: &Path, head: &str, rows: impl Iterator<Item = Vec<String>>) -> Result<(), CoreError> {
    let mut out = BufWriter::new(File::create(path)?);
    write!(out, "\u{feff}{head}\r\n")?;
    for row in rows {
        write!(out, "{}\r\n", row.join(","))?;
    }
    Ok(out.flush()?)
}

fn rounded(value: Option<f64>, digits: usize) -> String {
    value.map(|value| format!("{value:.digits$}")).unwrap_or_default()
}

/// The local time of the activity with its offset, such as `2026-12-25T07:00:00+07:00`.
fn local(ms: i64, offset_minutes: i32) -> String {
    let shifted = ms.saturating_add(i64::from(offset_minutes) * 60_000);
    let time = jiff::Timestamp::from_millisecond(shifted).unwrap_or(jiff::Timestamp::MIN);
    let (sign, minutes) = (if offset_minutes < 0 { '-' } else { '+' }, offset_minutes.unsigned_abs());
    format!("{}{sign}{:02}:{:02}", time.strftime("%Y-%m-%dT%H:%M:%S"), minutes / 60, minutes % 60)
}

fn activities_csv(path: &Path, activities: &[ActivityRow]) -> Result<(), CoreError> {
    let mut rows = Vec::with_capacity(activities.len());
    for a in activities {
        let start = local(a.started_at_ms, a.utc_offset_minutes);
        #[allow(clippy::cast_precision_loss)]
        let minutes = a.active_ms as f64 / 60_000.0;
        rows.push(vec![
            a.id.to_string(),
            start[..10].to_owned(),
            start,
            text::choice(&a.activity_type)?,
            text::choice(&a.source)?,
            cell(a.title.as_deref().unwrap_or_default()),
            rounded(Some(minutes), 2),
            rounded(a.distance_m.map(|m| m / 1000.0), 3),
            a.avg_heart_rate_bpm.map(|bpm| bpm.to_string()).unwrap_or_default(),
            a.superseded_by.is_none().to_string(),
            cell(a.notes.as_deref().unwrap_or_default()),
        ]);
    }
    let head = "id,date,start,type,source,title,active_minutes,distance_km,avg_heart_rate,counted,notes";
    table(path, head, rows.into_iter())
}

fn sets_csv(path: &Path, activities: &[ActivityRow], names: &HashMap<Uuid, String>) -> Result<(), CoreError> {
    let rows = activities.iter().flat_map(|a| {
        let date = local(a.started_at_ms, a.utc_offset_minutes)[..10].to_owned();
        a.gym.iter().flat_map(move |workout| {
            let date = date.clone();
            let name = cell(names.get(&workout.exercise_id).map_or("", String::as_str));
            (1..).zip(&workout.sets).map(move |(number, set)| {
                #[allow(clippy::cast_precision_loss)]
                let weight = set.weight_g.map(|g| (g as f64 / 1000.0).to_string()).unwrap_or_default();
                vec![
                    a.id.to_string(),
                    date.clone(),
                    name.clone(),
                    i32::to_string(&number),
                    set.reps.map(|reps| reps.to_string()).unwrap_or_default(),
                    weight,
                ]
            })
        })
    });
    table(path, "activity_id,date,exercise,set,reps,weight_kg", rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_cannot_become_a_formula_or_another_cell() {
        assert_eq!(cell("Chạy bộ"), "Chạy bộ");
        assert_eq!(cell("=1+1"), "\"'=1+1\"");
        assert_eq!(cell("@x"), "\"'@x\"");
        assert_eq!(cell("a, \"b\"\nc"), "\"a, \"\"b\"\"\nc\"");
        assert_eq!(cell(""), "");
    }

    #[test]
    fn the_local_time_has_its_offset() {
        assert_eq!(local(1_700_000_000_000, 420), "2023-11-15T05:13:20+07:00");
        assert_eq!(local(1_700_000_000_000, -210), "2023-11-14T18:43:20-03:30");
        assert_eq!(local(-62_135_596_800_000, 0), "0001-01-01T00:00:00+00:00");
    }
}
