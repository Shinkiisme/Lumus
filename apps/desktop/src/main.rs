mod agenda;
mod icons;
mod login;
mod preview;
mod reminders;
mod ui;

use reqwest::{blocking::Client, redirect::Policy};
use serde_json::{Value, json};
use std::{env, process::ExitCode, time::Duration};

const ENDPOINT: &str = "https://courses.fit.hcmus.edu.vn/webservice/rest/server.php";
const INVALID_TOKEN: &str = "Token không hợp lệ hoặc đã hết hạn.";
const LIST: &str = "mod_assign_get_assignments";
const STATUS: &str = "mod_assign_get_submission_status";
const FORUMS: &str = "mod_forum_get_forums_by_courses";
const DISCUSSIONS: &str = "mod_forum_get_forum_discussions";
type Result<T> = std::result::Result<T, &'static str>;

fn request(client: &Client, token: &str, method: &str, id: Option<u64>) -> Result<Value> {
    let mut form = vec![
        ("wstoken", token),
        ("wsfunction", method),
        ("moodlewsrestformat", "json"),
    ];
    let assignid;
    if let Some(id) = id {
        assignid = id.to_string();
        let key = if method == DISCUSSIONS {
            "forumid"
        } else {
            "assignid"
        };
        form.push((key, &assignid));
    }
    let response = client
        .post(ENDPOINT)
        .form(&form)
        .send()
        .map_err(|_| "Không kết nối được Courses.")?;
    if !response.status().is_success() {
        eprintln!("{method} HTTP {}", response.status());
        return Err("Courses không trả về kết quả thành công.");
    }
    response
        .json()
        .map_err(|_| "Phản hồi không phải JSON Moodle.")
}

fn check(data: &Value) -> Result<()> {
    if !data.is_object() {
        return Err("Sai định dạng Moodle.");
    }
    if data.get("exception").is_some() || data.get("errorcode").is_some() {
        return Err(match data["errorcode"].as_str() {
            Some("invalidtoken") => INVALID_TOKEN,
            Some("accessexception") => "Moodle từ chối quyền truy cập.",
            _ => "Moodle trả về lỗi.",
        });
    }
    if let Some(warnings) = data.get("warnings") {
        let warnings = warnings.as_array().ok_or("Sai định dạng cảnh báo.")?;
        if !warnings.is_empty() {
            let mut courses = 0;
            let mut modules = 0;
            for warning in warnings {
                match (warning["item"].as_str(), warning["warningcode"].as_str()) {
                    (Some("course"), Some("1" | "2")) => courses += 1,
                    (Some("module"), Some("1")) => modules += 1,
                    _ => (),
                }
            }
            eprintln!(
                "Có {} cảnh báo Moodle, dữ liệu có thể thiếu. Cảnh báo quyền truy cập ở cấp môn học: {courses}, cấp hoạt động: {modules}.",
                warnings.len()
            );
        }
    }
    Ok(())
}

fn probe(fetch: impl Fn(&str, Option<u64>) -> Result<Value>) -> Result<()> {
    println!("Đọc danh sách Assignment…");
    let list = fetch(LIST, None)?;
    check(&list)?;
    let courses = list["courses"]
        .as_array()
        .ok_or("Thiếu danh sách môn học.")?;
    let mut count = 0;
    let mut dated = 0;
    let mut sample = None;
    for course in courses {
        for a in course["assignments"]
            .as_array()
            .ok_or("Thiếu danh sách bài tập.")?
        {
            let id = a["id"]
                .as_u64()
                .filter(|id| *id > 0)
                .ok_or("Mã bài tập không hợp lệ.")?;
            let due = a["duedate"].as_u64().ok_or("Thiếu trường hạn nộp.")?;
            count += 1;
            if due > 0 {
                dated += 1;
            }
            // Moodle expects the assignment instance ID, not the course module ID.
            if a["teamsubmission"] == 0 && a["nosubmissions"] == 0 && sample.is_none() {
                sample = Some(id);
            }
        }
    }
    println!(
        "{} môn được trả về, {count} bài, {dated} bài có hạn nộp.",
        courses.len()
    );
    let id = sample.ok_or("Chưa có bài cá nhân phù hợp để kiểm tra trạng thái.")?;
    println!("Đọc trạng thái của một bài cá nhân…");
    let status = fetch(STATUS, Some(id))?;
    check(&status)?;
    match status["lastattempt"]["submission"]["status"].as_str() {
        Some("new" | "submitted" | "draft" | "reopened") => {
            println!("Đọc được trạng thái nộp bài.")
        }
        _ => return Err("Chưa xác minh được trạng thái nộp bài từ phản hồi."),
    }
    Ok(())
}

fn demo(method: &str, id: Option<u64>) -> Result<Value> {
    match (method, id) {
        (LIST, None) => Ok(json!({"courses":[{"assignments":[
            {"id":1,"cmid":12,"duedate":0,"teamsubmission":1,"nosubmissions":0},
            {"id":2,"cmid":13,"duedate":1800000000,"teamsubmission":0,"nosubmissions":0}
        ]}]})),
        (STATUS, Some(2)) => Ok(json!({"lastattempt":{"submission":{"status":"submitted"}}})),
        _ => Err("Yêu cầu thử sai."),
    }
}

fn run() -> Result<()> {
    match env::args().nth(1).as_deref() {
        Some("--demo") => {
            println!("MÔ PHỎNG NGOẠI TUYẾN • Dữ liệu giả lập");
            probe(demo)
        }
        Some(mode @ ("--live" | "--login" | "--token")) => {
            authenticated(mode, |client, token, _| {
                probe(|method, id| request(client, token, method, id))
            })
        }
        Some("--remind") => reminders::run(),
        None => ui::run(false, None),
        Some("--open") => ui::run(false, Some(env::args().nth(2).unwrap_or_default())),
        Some("--popup") => {
            let arg = |n| env::args().nth(n).unwrap_or_default();
            reminders::popup(&arg(2), &arg(3), &arg(4))
        }
        Some("--preview") => ui::run(true, None),
        Some("--help") => {
            println!(
                "Không tham số   Mở CourseFlow\n--remind Kiểm tra và gửi nhắc hạn một lần, không mở trình duyệt\n--preview   Xem giao diện mẫu ngoại tuyến\n--demo  Dữ liệu giả lập, không kết nối mạng\n--login Đăng nhập Courses bằng trình duyệt và lưu quyền\n--live  Dùng lại quyền đã lưu hoặc mở đăng nhập\n--token Nhập token thủ công cho một lần chạy"
            );
            Ok(())
        }
        _ => Err("Xem các tùy chọn bằng --help."),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn client() -> Result<Client> {
    Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "Không tạo được HTTPS client.")
}
fn authenticated<T>(mode: &str, verify: impl Fn(&Client, &str, bool) -> Result<T>) -> Result<T> {
    let client = client()?;
    if mode == "--live"
        && let Some(token) = login::saved()?
    {
        match verify(&client, &token, false) {
            Err(INVALID_TOKEN) => println!("Phiên đã hết hạn. Đang kết nối lại…"),
            result => return result,
        }
    }
    if mode != "--token" {
        let token = login::browser()?;
        let result = verify(&client, &token, true)?;
        login::save(&token)?;
        println!("Đã kiểm tra quyền và lưu vào kho khóa hệ thống.");
        return Ok(result);
    }
    let token =
        rpassword::prompt_password("Token Web Services được cấp cho CourseFlow (nhập ẩn): ")
            .map_err(|_| "Cần terminal tương tác.")?;
    if token.trim().is_empty() {
        return Err("Chưa nhập token.");
    }
    verify(&client, token.trim(), false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_individual_assignment_instance() {
        probe(demo).unwrap();
    }
    #[test]
    fn cannot_confirm_access_on_empty_or_denied_results() {
        for data in [
            json!({"courses":[]}),
            json!({"errorcode":"invalidtoken"}),
            json!({"courses":[{}]}),
        ] {
            assert!(
                probe(|method, _| {
                    assert_eq!(method, LIST);
                    Ok(data.clone())
                })
                .is_err()
            );
        }
    }
    #[test]
    fn list_access_does_not_prove_status_access() {
        for status in [
            json!({"errorcode":"accessexception"}),
            json!({"lastattempt":{}}),
        ] {
            assert!(
                probe(|m, id| if m == LIST {
                    demo(m, id)
                } else {
                    Ok(status.clone())
                })
                .is_err()
            );
        }
    }
}
