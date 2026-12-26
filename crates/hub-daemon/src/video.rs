//! Takes in a film that the browser cannot play, piece by piece, and has Windows make an MP4 of it.
//! Both files are temporary and are gone once the page has what it needs.
use crate::pictures::lock;
use crate::server::ApiResult;
use hub_win32::transcode::{to_small_mp4, TranscodeError};
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAX_FILE: u64 = 1024 * 1024 * 1024;
/// One piece.
pub(crate) const MAX_PIECE: usize = 2 * 1024 * 1024;
/// What Windows looks at to tell what a file is, besides the file itself.
const KINDS: [&str; 16] = [
    "mp4", "m4v", "mov", "wmv", "asf", "avi", "mkv", "webm", "3gp", "3g2", "mpg", "mpeg", "m2ts",
    "mts", "ts", "vob",
];

type Outcome = Arc<Mutex<Option<Result<(), &'static str>>>>;

struct Job {
    id: u64,
    input: PathBuf,
    output: PathBuf,
    size: u64,
    file: Option<File>,
    received: u64,
    outcome: Outcome,
}

pub(crate) struct Converter {
    folder: PathBuf,
    job: Option<Job>,
    jobs: u64,
}

impl Converter {
    pub fn new(config_path: &Path) -> Self {
        let mut converter = Self {
            folder: config_path.with_file_name("wall"),
            job: None,
            jobs: 0,
        };
        converter.clear();
        converter
    }

    /// Also takes away what an earlier run left behind.
    pub fn clear(&mut self) {
        self.job = None;
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with("convert-") {
                // One that is still being read goes next time.
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    /// `{"name":…,"size":…}`
    pub fn begin(&mut self, raw: &[u8]) -> ApiResult {
        const FULL: (u16, &str) = (500, "影片沒有辦法暫存，請確認磁碟還有空間");
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "invalid JSON"))?;
        let size = body["size"].as_u64().filter(|size| *size > 0);
        let size = size.ok_or((400, "這個檔案是空的"))?;
        if size > MAX_FILE {
            return Err((413, "這段影片超過 1 GB，太大了。請先剪短再試"));
        }
        let kind = body["name"].as_str().and_then(|name| name.rsplit_once('.'));
        let kind = kind.map(|(_, kind)| kind.to_ascii_lowercase());
        let kind = KINDS
            .into_iter()
            .find(|known| Some(*known) == kind.as_deref());
        let kind = kind.ok_or((415, "不認得這種影片檔。可以試 MP4、MOV、WMV、AVI 或 MKV"))?;
        self.clear();
        fs::create_dir_all(&self.folder).map_err(|_| FULL)?;
        self.jobs += 1;
        let (id, own) = (self.jobs, std::process::id());
        let path = |end: &str| self.folder.join(format!("convert-{own}-{id}{end}"));
        let input = path(&format!("-in.{kind}"));
        let file = (OpenOptions::new().write(true).create_new(true)).open(&input);
        self.job = Some(Job {
            id,
            input,
            output: path("-out.mp4"),
            size,
            file: Some(file.map_err(|_| FULL)?),
            received: 0,
            outcome: Outcome::default(),
        });
        Ok(json!({"source": id}))
    }

    fn job(&mut self, id: &str) -> Result<&mut Job, (u16, &'static str)> {
        let job = self.job.as_mut().filter(|job| job.id.to_string() == id);
        job.ok_or((404, "這次的轉換已經結束，請重新選一次檔案"))
    }

    /// The next piece; with the last one the conversion starts. `place`: `<id>/<offset>`.
    pub fn piece(&mut self, place: &str, bytes: &[u8]) -> ApiResult {
        let (id, offset) = place.split_once('/').ok_or((404, "route not found"))?;
        let job = self.job(id)?;
        let fits = offset.parse() == Ok(job.received)
            && !bytes.is_empty()
            && job.received + bytes.len() as u64 <= job.size;
        let file = job.file.as_mut().filter(|_| fits);
        file.ok_or((409, "影片沒有完整傳過來，請再試一次"))?
            .write_all(bytes)
            .map_err(|_| (500, "影片沒有辦法暫存，請確認磁碟還有空間"))?;
        job.received += bytes.len() as u64;
        if job.received == job.size {
            job.file = None;
            let (input, output) = (job.input.clone(), job.output.clone());
            let outcome = Arc::clone(&job.outcome);
            let work = move || {
                let result = to_small_mp4(&input, &output).map_err(|error| match error {
                    TranscodeError::Unreadable => "Windows 也讀不了這段影片：檔案可能壞了，或這台電腦沒有它的解碼器。請先用別的程式轉成 MP4（H.264）",
                    TranscodeError::Unavailable => "這台電腦的 Windows 沒有媒體功能，沒辦法轉換。請先用別的程式轉成 MP4（H.264）",
                    TranscodeError::Failed => "影片轉到一半失敗了，請確認磁碟還有空間後再試一次",
                });
                let _ = fs::remove_file(input);
                *lock(&outcome) = Some(result);
            };
            (std::thread::Builder::new().name("film-converter".into()))
                .spawn(work)
                .map_err(|_| (500, "現在沒辦法開始轉換，請稍後再試一次"))?;
        }
        Ok(json!({"received": job.received}))
    }

    pub fn state(&mut self, id: &str) -> ApiResult {
        let job = self.job(id)?;
        Ok(match *lock(&job.outcome) {
            None if job.file.is_some() => json!({"state": "receiving"}),
            None => json!({"state": "converting"}),
            Some(Ok(())) => json!({"state": "ready"}),
            Some(Err(text)) => json!({"state": "failed", "error": hub_lang::tr(text)}),
        })
    }

    pub fn film(&mut self, id: &str) -> Result<Vec<u8>, (u16, &'static str)> {
        let job = self.job(id)?;
        if *lock(&job.outcome) != Some(Ok(())) {
            return Err((409, "影片還沒轉好"));
        }
        fs::read(&job.output).map_err(|_| (500, "讀不到轉好的影片，請再試一次"))
    }
}
impl Drop for Converter {
    fn drop(&mut self) {
        self.clear();
    }
}
