use super::*;
use crate::{INFO, LIST, STATUS, account, check, login, reminders::html_text, request};
use reqwest::blocking::{
    Client,
    multipart::{Form, Part},
};
use serde_json::Value;
use std::io::Read;
const SAVE: &str = "mod_assign_save_submission";
const SUBMIT: &str = "mod_assign_submit_for_grading";
const NO: &str =
    "Bài chưa mở, đã khoá hoặc bạn không có quyền nộp. Hãy mở bài trên Courses để xem.";
pub fn inspect(site: Site, id: u64) -> Result<Snapshot> {
    let s = read(site, id)?;
    if s.web_form.is_some() && !s.web_editable || s.web_form.is_none() && !s.edit && !s.submit {
        return Err(NO);
    }
    Ok(s)
}
pub(super) fn read(site: Site, id: u64) -> Result<Snapshot> {
    Session::new(site, id)?.inspect()
}
pub(super) struct Session {
    client: Client,
    transfer: Client,
    token: String,
    site: Site,
    id: u64,
}
impl Session {
    pub(super) fn new(site: Site, id: u64) -> Result<Self> {
        Ok(Self {
            client: crate::client()?,
            transfer: crate::client_with_timeout(std::time::Duration::from_secs(240))?,
            token: login::saved(site)?.ok_or(crate::INVALID_TOKEN)?,
            site,
            id,
        })
    }
    fn write(&self, method: &str, fields: &[(&str, String)]) -> Result<()> {
        let response: Value = self
            .client
            .post(format!("{}/webservice/rest/server.php", self.site.url))
            .form(
                &[
                    ("wstoken", self.token.as_str()),
                    ("wsfunction", method),
                    ("moodlewsrestformat", "json"),
                    ("assignmentid", &self.id.to_string()),
                ]
                .into_iter()
                .chain(fields.iter().map(|(k, v)| (*k, v.as_str())))
                .collect::<Vec<_>>(),
            )
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| INVALID)?;
        if response.as_array().is_some_and(Vec::is_empty) {
            Ok(())
        } else {
            Err(INVALID)
        }
    }
}
fn yes(v: &Value) -> bool {
    v == true || v == 1
}
fn no(v: &Value) -> bool {
    v == false || v == 0
}
fn parse(site: Site, a: &Value, info: &Value, last: &Value) -> Result<Snapshot> {
    let id = a["id"].as_u64().ok_or(INVALID)?;
    let mut s = mock(site, id);
    s.mock = false;
    s.account = account(info)?;
    if !no(&a["nosubmissions"])
        || !yes(&last["submissionsenabled"])
        || [
            "teamsubmission",
            "submissiondrafts",
            "requiresubmissionstatement",
        ]
        .iter()
        .any(|key| !yes(&a[*key]) && !no(&a[*key]))
    {
        return Err(INVALID);
    }
    let team = yes(&a["teamsubmission"]);
    if team {
        s.group =
            Some(last["submissiongroup"].as_u64().filter(|i| *i > 0).ok_or(
                "Chưa rõ bạn thuộc nhóm nào của bài này. Hãy mở bài trên Courses để xem.",
            )?);
        s.pending = last["submissiongroupmemberswhoneedtosubmit"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
    }
    let sub = &last[if team { "teamsubmission" } else { "submission" }];
    if sub.is_object() {
        if team && sub["groupid"].as_u64() != s.group || !team && sub["userid"] != s.account {
            return Err(INVALID);
        }
        s.attempt = sub["attemptnumber"].as_u64().ok_or(INVALID)?;
    } else if !sub.is_null() {
        return Err(INVALID);
    }
    s.status = match sub["status"].as_str() {
        Some("draft") => Status::Draft,
        Some("submitted") => Status::Submitted,
        Some("new" | "reopened") => Status::Open,
        None if sub.is_null() => Status::Open,
        _ => return Err(INVALID),
    };
    s.draft_enabled = yes(&a["submissiondrafts"]);
    if yes(&a["requiresubmissionstatement"]) {
        let text = html_text(a["submissionstatement"].as_str().ok_or(INVALID)?);
        if text.is_empty() {
            return Err(INVALID);
        }
        s.statement = Some(text)
    }
    // FIT exposes the choice as a plugin, independently of Moodle team submissions.
    let fitnhom = ["submission", "teamsubmission"].iter().any(|key| {
        last[*key]["plugins"]
            .as_array()
            .is_some_and(|plugins| plugins.iter().any(|p| p["type"] == "fitnhom"))
    });
    if fitnhom || (s.statement.is_some() && !s.draft_enabled) {
        s.web_editable = yes(&last["canedit"]) && no(&last["locked"]);
        let cmid = a["cmid"].as_u64().filter(|id| *id > 0).ok_or(INVALID)?;
        s.due = a["duedate"]
            .as_i64()
            .ok_or(INVALID)?
            .max(last["extensionduedate"].as_i64().unwrap_or(0));
        s.edit = false;
        s.submit = false;
        s.web_form = Some(WebForm {
            url: format!(
                "{}/mod/assign/view.php?id={cmid}&action=editsubmission",
                site.url
            ),
            fitnhom,
        });
        return Ok(s);
    }
    let configs = a["configs"].as_array().ok_or(INVALID)?;
    let cfg = |p: &str, k: &str| {
        configs
            .iter()
            .find(|v| v["subtype"] == "assignsubmission" && v["plugin"] == p && v["name"] == k)
            .and_then(|v| v["value"].as_str())
            .unwrap_or("")
    };
    if configs.iter().any(|v| {
        v["subtype"] == "assignsubmission"
            && v["name"] == "enabled"
            && v["value"] == "1"
            && !matches!(
                v["plugin"].as_str(),
                Some("file" | "onlinetext" | "comments")
            )
    }) {
        return Err(INVALID);
    }
    let has = |name: &str| {
        info["functions"]
            .as_array()
            .is_some_and(|f| f.iter().any(|v| v["name"] == name))
    };
    let upload = cfg("file", "enabled") == "1";
    s.max_files = if upload {
        cfg("file", "maxfilesubmissions")
            .parse()
            .map_err(|_| INVALID)?
    } else {
        0
    };
    s.max_bytes = cfg("file", "maxsubmissionsizebytes").parse().unwrap_or(0);
    if let Some(cap) = info["usermaxuploadfilesize"].as_u64().filter(|n| *n > 0)
        && (s.max_bytes == 0 || cap < s.max_bytes)
    {
        s.max_bytes = cap;
    }
    s.extensions = cfg("file", "filetypeslist").to_string();
    s.allow_text = cfg("onlinetext", "enabled") == "1";
    if s.allow_text && cfg("onlinetext", "wordlimitenabled") == "1" {
        s.max_words = cfg("onlinetext", "wordlimit")
            .parse()
            .map_err(|_| INVALID)?;
    }
    if s.max_files == 0 && !s.allow_text {
        return Err(INVALID);
    }
    let extension = last["extensionduedate"].as_i64().unwrap_or(0);
    s.due = extension.max(a["duedate"].as_i64().ok_or(INVALID)?);
    let now = chrono::Utc::now().timestamp();
    let cutoff = a["cutoffdate"].as_i64().ok_or(INVALID)?;
    let ready = no(&last["locked"])
        && now >= a["allowsubmissionsfromdate"].as_i64().ok_or(INVALID)?
        && (cutoff == 0 || now < cutoff.max(extension))
        && last["timelimit"].as_i64().unwrap_or(0) == 0
        && a["timelimit"].as_i64().unwrap_or(0) == 0
        && (!s.draft_enabled || has(SUBMIT));
    s.edit = ready && yes(&last["canedit"]) && has(SAVE) && (!upload || yes(&info["uploadfiles"]));
    s.submit = ready && s.draft_enabled && yes(&last["cansubmit"]);
    s.policy = Sha256::digest(serde_json::to_vec(a).map_err(|_| INVALID)?).to_vec();
    s.version = Sha256::digest(serde_json::to_vec(&(a, last)).map_err(|_| INVALID)?).to_vec();
    if sub.is_null() {
        return Ok(s);
    }
    let plugins = sub["plugins"].as_array().ok_or(INVALID)?;
    if upload
        && !plugins.iter().any(|p| {
            p["type"] == "file" && p["fileareas"].as_array().is_some_and(|a| !a.is_empty())
        })
        || s.allow_text
            && !plugins
                .iter()
                .any(|p| p["type"] == "onlinetext" && p["editorfields"].is_array())
    {
        return Err(INVALID);
    }
    for plugin in plugins {
        for area in plugin["fileareas"].as_array().into_iter().flatten() {
            for f in area["files"].as_array().ok_or(INVALID)? {
                if plugin["type"] != "file"
                    || !upload
                    || f["filepath"].as_str().is_some_and(|p| p != "/")
                {
                    return Err(INVALID);
                }
                let n = f["filename"].as_str().ok_or(INVALID)?;
                if name(std::path::Path::new(n))? != n
                    || s.files.iter().any(|old| old.eq_ignore_ascii_case(n))
                {
                    return Err(INVALID);
                }
                s.files.push(n.into());
                s.remote.push(Remote {
                    url: f["fileurl"].as_str().ok_or(INVALID)?.into(),
                    size: f["filesize"].as_u64().ok_or(INVALID)?,
                });
            }
        }
        for editor in plugin["editorfields"].as_array().into_iter().flatten() {
            let raw = editor["text"].as_str().ok_or(INVALID)?;
            if raw.is_empty() {
                continue;
            }
            if plugin["type"] != "onlinetext"
                || !s.allow_text
                || s.text.is_some()
                || raw.contains("@@PLUGINFILE@@")
            {
                return Err(INVALID);
            }
            let format = editor["format"].as_u64().ok_or(INVALID)?;
            let plain = match format {
                1 => html_text(raw),
                2 => raw.into(),
                _ => return Err(INVALID),
            };
            if plain.contains("[Ảnh]") || plain.trim().is_empty() {
                return Err(INVALID);
            }
            s.text = Some(plain);
            s.raw_text = Some((raw.into(), format));
        }
    }
    if matches!(s.status, Status::Submitted | Status::Draft)
        && s.text.is_none()
        && s.files.is_empty()
    {
        return Err(INVALID);
    }
    Ok(s)
}
fn uploaded(v: &Value, item: u64, n: &str, size: usize) -> Result<u64> {
    let f = &v[0];
    if !v.as_array().is_some_and(|v| v.len() == 1)
        || f["filename"] != n
        || f["filearea"] != "draft"
        || f["filepath"] != "/"
        || f["filesize"] != size
        || !f["error"].is_null()
    {
        return Err(INVALID);
    }
    f["itemid"]
        .as_u64()
        .filter(|i| *i != 0 && (item == 0 || *i == item))
        .ok_or(INVALID)
}
impl Courses for Session {
    fn inspect(&self) -> Result<Snapshot> {
        if login::saved(self.site)?.as_ref() != Some(&self.token) {
            return Err(CHANGED);
        }
        let fetch = |method, id| -> Result<Value> {
            let v = request(self.site, &self.client, &self.token, method, id)?;
            check(&v)?;
            Ok(v)
        };
        let info = fetch(INFO, None)?;
        let list = fetch(LIST, None)?;
        let a = list["courses"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .flat_map(|c| c["assignments"].as_array().into_iter().flatten())
            .find(|a| a["id"] == self.id)
            .ok_or(NO)?;
        let status = fetch(STATUS, Some(self.id))?;
        if login::saved(self.site)?.as_ref() != Some(&self.token) {
            return Err(CHANGED);
        }
        parse(self.site, a, &info, &status["lastattempt"])
    }
    fn download(&self, m: &Remote) -> Result<Vec<u8>> {
        let url = reqwest::Url::parse(&m.url).map_err(|_| INVALID)?;
        if url.origin().ascii_serialization() != self.site.url
            || url.password().is_some()
            || !url.username().is_empty()
            || !url.path().starts_with("/webservice/pluginfile.php/")
            || m.size > LIMIT
        {
            return Err(INVALID);
        }
        let mut buf = vec![];
        self.transfer
            .get(url)
            .query(&[("token", &self.token)])
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| INVALID)?
            .take(m.size + 1)
            .read_to_end(&mut buf)
            .map_err(|_| INVALID)?;
        if buf.len() as u64 != m.size {
            return Err(INVALID);
        }
        Ok(buf)
    }
    fn upload(&self, item: u64, n: &str, b: &[u8]) -> Result<u64> {
        let size = b.len();
        let form = Form::new()
            .text("token", self.token.clone())
            .text("itemid", item.to_string())
            .part("file_1", Part::bytes(b.to_vec()).file_name(n.to_owned()));
        let v: Value = self
            .transfer
            .post(format!("{}/webservice/upload.php", self.site.url))
            .multipart(form)
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| INVALID)?;
        uploaded(&v, item, n, size)
    }
    fn save(&self, r: &Review, item: u64) -> Result<()> {
        let mut f = vec![];
        if r.snap.max_files > 0 {
            f.push(("plugindata[files_filemanager]", item.to_string()));
        }
        if r.snap.allow_text {
            let text = &r.draft.text;
            let (body, format) = if r.snap.text.as_ref() == Some(text) {
                r.snap.raw_text.clone().ok_or(INVALID)?
            } else {
                (text.clone(), 2)
            };
            f.extend([
                ("plugindata[onlinetext_editor][text]", body),
                ("plugindata[onlinetext_editor][format]", format.to_string()),
                ("plugindata[onlinetext_editor][itemid]", "0".into()),
            ]);
        }
        self.write(SAVE, &f)
    }
    fn submit(&self, statement: bool) -> Result<()> {
        self.write(
            SUBMIT,
            &[("acceptsubmissionstatement", u8::from(statement).to_string())],
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn upload_requires_exact_draft_and_file() {
        let mut files = json!([{"itemid":52,"filearea":"draft","filepath":"/","filename":"Bài.zip","filesize":3}]);
        assert_eq!(uploaded(&files, 0, "Bài.zip", 3), Ok(52));
        assert_eq!(uploaded(&files, 52, "Bài.zip", 3), Ok(52));
        assert!(uploaded(&files, 62, "Bài.zip", 3).is_err());
        assert!(uploaded(&files, 52, "Bai.zip", 3).is_err());
        assert!(uploaded(&files, 52, "Bài.zip", 8).is_err());
        files[0]["error"] = json!("duplicate");
        assert!(uploaded(&files, 52, "Bài.zip", 3).is_err());
    }
    #[test]
    fn fitnhom_needs_the_web_form_even_when_moodle_calls_it_individual() {
        let a = json!({"id":8,"cmid":42,"nosubmissions":0,"submissiondrafts":0,"teamsubmission":0,
            "requiresubmissionstatement":1,"submissionstatement":"<p>Cam kết</p>","duedate":123});
        let info = json!({"userid":15});
        let mut last = json!({"submissionsenabled":true,"canedit":true,"locked":false,
            "submission":{"userid":15,"attemptnumber":0,"status":"new","plugins":[{"type":"fitnhom"}]}});
        let site = crate::SITES[0];
        let snap = parse(site, &a, &info, &last).unwrap();
        assert!(snap.group.is_none());
        let form = snap.web_form.as_ref().unwrap();
        assert!(form.fitnhom);
        assert_eq!(
            form.url,
            "https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=42&action=editsubmission"
        );
        assert_eq!(snap.statement.as_deref(), Some("Cam kết"));
        assert!(
            review(
                snap,
                Draft {
                    text: "test".into(),
                    ..Default::default()
                }
            )
            .is_err()
        );
        last["locked"] = json!(true);
        assert!(!parse(site, &a, &info, &last).unwrap().web_editable);
    }
    #[test]
    fn permissions_and_team_are_separate() {
        let mut a = json!({"id":8,"nosubmissions":0,"submissiondrafts":1,"teamsubmission":1,"requiresubmissionstatement":1,
      "submissionstatement":"<p>Cam kết</p>","configs":[{"subtype":"assignsubmission","plugin":"onlinetext","name":"enabled","value":"1"}],
      "duedate":1,"cutoffdate":0,"allowsubmissionsfromdate":0});
        let mut info = json!({"userid":15,"functions":[{"name":SAVE},{"name":SUBMIT}]});
        let mut last = json!({"submissionsenabled":true,"canedit":true,"locked":false,"extensionduedate":4,"submission":{"userid":15,"attemptnumber":0,"status":"new","plugins":[{"type":"onlinetext","editorfields":[]}]}});
        let site = crate::SITES[0];
        assert!(parse(site, &a, &info, &last).is_err());
        last["submissiongroup"] = json!(36);
        last["teamsubmission"] = json!({"status":"draft","attemptnumber":1,"groupid":36,"plugins":[{"type":"onlinetext","editorfields":[{"text":"<p>Team</p>","format":1}]}]});
        let s = parse(site, &a, &info, &last).unwrap();
        assert_eq!(s.group, Some(36));
        assert!(s.edit);
        assert_eq!(s.due, 4);
        assert_eq!(s.text.as_deref(), Some("Team"));
        assert_eq!(s.statement.as_deref(), Some("Cam kết"));
        last["locked"] = json!(true);
        assert!(!parse(site, &a, &info, &last).unwrap().edit);
        last["locked"] = json!(false);
        info["functions"] = json!([]);
        assert!(!parse(site, &a, &info, &last).unwrap().edit);
        a["submissiondrafts"] = json!(0);
        assert!(parse(site, &a, &info, &last).is_err());
        a["submissiondrafts"] = json!(1);
        a["teamsubmission"] = json!(0);
        assert_eq!(parse(site, &a, &info, &last).unwrap().status, Status::Open);
    }
}
