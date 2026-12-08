use crate::{
    db::{required, AppResult},
    models::*,
};
use std::{collections::HashSet, fs::File, io::Read, path::Path};

pub fn read_text(path: &Path) -> AppResult<String> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("文件超过 16 MB。".into());
    }
    if let Ok(text) = std::str::from_utf8(&bytes) {
        return Ok(text.trim_start_matches('\u{feff}').into());
    }
    encoding_rs::GB18030
        .decode_without_bom_handling_and_without_replacement(&bytes)
        .map(|s| s.into_owned())
        .ok_or_else(|| "请将文件保存为 UTF-8 或 GB18030。".into())
}

pub fn read_score_updates(text: &str, roster: Vec<SessionMember>) -> AppResult<Vec<SessionResult>> {
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let headers = reader.headers()?.clone();
    let no = headers
        .iter()
        .position(|name| name == "学号")
        .ok_or("CSV 需要学号列。")?;
    let score = headers
        .iter()
        .position(|name| name == "成绩")
        .ok_or("CSV 需要成绩列。")?;
    let mut seen = HashSet::new();
    let mut output = Vec::new();
    for values in reader.records() {
        let values = values?;
        let student_no = required(&values[no], "学号")?;
        if !seen.insert(student_no.to_owned()) {
            return Err(format!("学号 {student_no} 重复。").into());
        }
        let previous = roster
            .iter()
            .find(|r| r.student_no == student_no)
            .ok_or_else(|| format!("学号 {student_no} 不在场次名单。"))?;
        output.push(SessionResult {
            student_no: student_no.into(),
            score: required(&values[score], "成绩")?.into(),
            attendance: previous.attendance.clone(),
            result: previous.result.clone(),
            follow_up: previous.follow_up.clone(),
        });
    }
    if output.is_empty() {
        return Err("CSV 中没有成绩。".into());
    }
    Ok(output)
}

pub fn safe_cell(value: &str) -> String {
    if value.starts_with(['\t', '\r', '\n'])
        || value
            .trim_start()
            .starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
    {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

pub fn write_csv(
    path: &Path,
    headers: &[&str],
    rows: impl IntoIterator<Item = Vec<String>>,
) -> AppResult<()> {
    use std::io::Write;
    let mut file = File::create(path)?;
    file.write_all(b"\xEF\xBB\xBF")?;
    let mut csv = csv::Writer::from_writer(file);
    csv.write_record(headers)?;
    for row in rows {
        csv.write_record(row.iter().map(|value| safe_cell(value)))?;
    }
    csv.flush()?;
    Ok(())
}
