//! The weather of one place, from Open-Meteo (<https://open-meteo.com>, CC BY 4.0, no account).
//!
//! Nothing is asked before the user has chosen a place, and only while something shows it. Then the
//! service learns the coordinates of the place and nothing else.
use crate::server::ApiResult;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(8);
const PACE: Duration = Duration::from_secs(20 * 60);
/// After a failure.
const AGAIN: Duration = Duration::from_secs(60);
/// Older than this is no weather any more.
const OLD: Duration = Duration::from_secs(3 * 3600);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sky {
    Clear,
    Clouds,
    Overcast,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Thunder,
}
impl Sky {
    /// By the weather codes of the WMO.
    fn of(code: u64) -> Self {
        match code {
            0 | 1 => Self::Clear,
            2 => Self::Clouds,
            45 | 48 => Self::Fog,
            51..=57 => Self::Drizzle,
            61..=67 | 80..=82 => Self::Rain,
            71..=77 | 85 | 86 => Self::Snow,
            95.. => Self::Thunder,
            _ => Self::Overcast,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Clear => "晴",
            Self::Clouds => "多雲",
            Self::Overcast => "陰",
            Self::Fog => "霧",
            Self::Drizzle => "毛毛雨",
            Self::Rain => "下雨",
            Self::Snow => "下雪",
            Self::Thunder => "雷雨",
        }
    }
}

/// In whole degrees Celsius.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Weather {
    pub sky: Sky,
    pub now: i8,
    pub low: i8,
    pub high: i8,
}
impl Weather {
    fn of(answer: &Value) -> Option<Self> {
        let degrees = |value: &Value| Some(value.as_f64()?.round().clamp(-99.0, 99.0) as i8);
        let (current, daily) = (&answer["current"], &answer["daily"]);
        Some(Self {
            sky: Sky::of(current["weather_code"].as_u64()?),
            now: degrees(&current["temperature_2m"])?,
            low: degrees(&daily["temperature_2m_min"][0])?,
            high: degrees(&daily["temperature_2m_max"][0])?,
        })
    }
    pub fn json(self) -> Value {
        json!({"sky": hub_lang::tr(self.sky.name()), "now": self.now, "low": self.low, "high": self.high})
    }
}

/// What a key can say about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Report {
    NoPlace,
    Unknown,
    Known(Weather),
}

#[derive(Clone, PartialEq, Debug)]
struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
}
impl Place {
    fn from(value: &Value) -> Option<Self> {
        let number = |name: &str, limit: f64| value[name].as_f64().filter(|n| n.abs() <= limit);
        let name = value["name"].as_str()?.trim();
        Some(Self {
            name: name.chars().take(40).collect(),
            latitude: number("latitude", 90.0)?,
            longitude: number("longitude", 180.0)?,
        })
        .filter(|place| !place.name.is_empty())
    }
    fn json(&self) -> Value {
        json!({"name": self.name, "latitude": self.latitude, "longitude": self.longitude})
    }
}

#[derive(Default)]
struct State {
    path: PathBuf,
    place: Option<Place>,
    asked: Option<Instant>,
    /// When the service was asked for this place, and whether it answered.
    tried: Option<(Instant, bool)>,
    latest: Option<(Instant, Weather)>,
}

pub(crate) struct WeatherReader {
    state: Arc<Mutex<State>>,
    simulated: bool,
    computer: bool,
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}
impl WeatherReader {
    pub fn open(config_path: &Path, simulated: bool, computer: bool) -> Self {
        let path = config_path.with_file_name("weather.json");
        let saved = fs::read(&path).ok();
        let saved: Option<Value> = saved.and_then(|raw| serde_json::from_slice(&raw).ok());
        let state = Arc::new(Mutex::new(State {
            path,
            place: saved.as_ref().and_then(Place::from),
            ..Default::default()
        }));
        let (mut stop, mut thread) = (None, None);
        if !simulated && computer {
            let (send, stopped) = mpsc::channel();
            let state = Arc::clone(&state);
            let name = std::thread::Builder::new().name("weather".into());
            thread = name.spawn(move || watch(&state, &stopped)).ok();
            stop = Some(send);
        }
        Self {
            state,
            simulated,
            computer,
            stop,
            thread,
        }
    }

    pub fn latest(&self) -> Report {
        let mut state = lock(&self.state);
        state.asked = Some(Instant::now());
        if state.place.is_none() {
            return Report::NoPlace;
        }
        if self.simulated {
            return Report::Known(Weather {
                sky: Sky::Clouds,
                now: 23,
                low: 18,
                high: 26,
            });
        }
        let fresh = state.latest.filter(|(at, _)| at.elapsed() < OLD);
        fresh.map_or(Report::Unknown, |(_, weather)| Report::Known(weather))
    }

    /// `null` while no place is chosen.
    pub fn place(&self) -> Value {
        let state = lock(&self.state);
        state.place.as_ref().map_or(Value::Null, Place::json)
    }

    /// `null` for none: then nothing is asked any more.
    pub fn choose(&self, raw: &[u8]) -> ApiResult {
        const WRONG: (u16, &str) = (400, "這個地點的資料不完整，請重新選一次");
        let body: Value = serde_json::from_slice(raw).map_err(|_| WRONG)?;
        let place = match &body["place"] {
            Value::Null => None,
            place => Some(Place::from(place).ok_or(WRONG)?),
        };
        let mut state = lock(&self.state);
        let text = place.as_ref().map_or(Value::Null, Place::json).to_string();
        let tmp = state.path.with_extension("tmp");
        fs::create_dir_all(state.path.parent().unwrap_or(Path::new(".")))
            .and_then(|()| fs::write(&tmp, text))
            .and_then(|()| fs::rename(&tmp, &state.path))
            .map_err(|_| (500, "設定沒有存成功，請確認磁碟還有空間"))?;
        (state.place, state.tried, state.latest) = (place, None, None);
        let saved = state.place.as_ref().map_or(Value::Null, Place::json);
        Ok(json!({"place": saved}))
    }

    /// Places with such a name. Asks the service, because the user has just said so.
    pub fn search(&self, raw: &[u8]) -> ApiResult {
        let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "請填城市名稱"))?;
        let name = body["name"].as_str().unwrap_or_default().trim().to_owned();
        if name.is_empty() || name.chars().count() > 60 {
            return Err((400, "請填城市名稱"));
        }
        if self.simulated {
            let place = json!({"name": name, "area": hub_lang::tr("虛擬體驗"), "latitude": 25.0, "longitude": 121.5});
            return Ok(json!({"places": [place]}));
        }
        if !self.computer {
            return Err((422, "這裡不能連網"));
        }
        let address = format!(
            "https://geocoding-api.open-meteo.com/v1/search?name={}&count=6&language={}",
            encoded(&name),
            hub_lang::current().split('-').next().unwrap_or("en")
        );
        let text = hub_win32::web::fetch(&address, Duration::from_secs(6));
        let text = text.ok_or((502, "連不上天氣服務，請確認網路後再試"))?;
        let answer: Value = serde_json::from_str(&text).unwrap_or_default();
        let found = answer["results"].as_array().cloned().unwrap_or_default();
        let place = |one: &Value| {
            let place = Place::from(one)?;
            let areas = ["admin1", "country"].map(|area| one[area].as_str().unwrap_or_default());
            let mut listed = place.json();
            listed["area"] = json!(areas.join(" ").trim());
            Some(listed)
        };
        Ok(json!({"places": found.iter().filter_map(place).collect::<Vec<_>>()}))
    }
}
impl Drop for WeatherReader {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// For an address: everything but letters and digits as `%XX`.
fn encoded(text: &str) -> String {
    let byte = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => char::from(b).to_string(),
        _ => format!("%{b:02X}"),
    };
    text.bytes().map(byte).collect()
}

fn watch(state: &Mutex<State>, stopped: &mpsc::Receiver<()>) {
    let wait = Duration::from_millis(500);
    while stopped.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
        let place = {
            let mut state = lock(state);
            let shown = state.asked.is_some_and(|at| at.elapsed() < PATIENCE);
            let pace = |worked| if worked { PACE } else { AGAIN };
            let due = state
                .tried
                .is_none_or(|(at, worked)| at.elapsed() > pace(worked));
            let place = state.place.clone().filter(|_| shown && due);
            if place.is_some() {
                state.tried = Some((Instant::now(), false));
            }
            place
        };
        let Some(place) = place else { continue };
        // Two digits are about a kilometre, and nobody has to know more.
        let address = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1",
            place.latitude, place.longitude
        );
        let text = hub_win32::web::fetch(&address, Duration::from_secs(10));
        let answer: Option<Value> = text.and_then(|text| serde_json::from_str(&text).ok());
        let mut state = lock(state);
        // Another place can have been chosen meanwhile.
        if let (Some(weather), true) = (
            answer.as_ref().and_then(Weather::of),
            state.place.as_ref() == Some(&place),
        ) {
            state.latest = Some((Instant::now(), weather));
            state.tried = Some((Instant::now(), true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_known_or_asked_without_a_place() {
        let folder = std::env::temp_dir().join(format!("masterhub-weather-{}", std::process::id()));
        let config = folder.join("profiles.json");
        let reader = WeatherReader::open(&config, false, false);
        assert!(reader.thread.is_none() && reader.place().is_null());
        assert_eq!(reader.latest(), Report::NoPlace);
        for bad in [
            "x",
            r#"{"place":{"name":"a"}}"#,
            r#"{"place":{"name":" ","latitude":1,"longitude":1}}"#,
            r#"{"place":{"name":"a","latitude":91,"longitude":1}}"#,
        ] {
            assert_eq!(reader.choose(bad.as_bytes()).unwrap_err().0, 400, "{bad}");
        }
        assert!(!folder.exists());
        let place = json!({"name": "臺北市", "latitude": 25.04, "longitude": 121.56});
        let body = json!({ "place": place }).to_string();
        reader.choose(body.as_bytes()).unwrap();
        assert_eq!(WeatherReader::open(&config, false, false).place(), place);
        assert_eq!(reader.latest(), Report::Unknown);
        let known = WeatherReader::open(&config, true, true).latest();
        assert!(matches!(known, Report::Known(_)));
        reader.choose(br#"{"place":null}"#).unwrap();
        let reader = WeatherReader::open(&config, false, false);
        assert_eq!(reader.latest(), Report::NoPlace);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_answer_becomes_whole_degrees() {
        let answer = json!({"current": {"temperature_2m": 11.3, "weather_code": 53},
            "daily": {"temperature_2m_max": [12.8], "temperature_2m_min": [-0.6]}});
        let expected = Weather {
            sky: Sky::Drizzle,
            now: 11,
            low: -1,
            high: 13,
        };
        assert_eq!(Weather::of(&answer), Some(expected));
        assert_eq!(Weather::of(&json!({"current": {}})), None);
        assert_eq!(encoded("New 臺"), "New%20%E8%87%BA");
        assert_eq!(Sky::of(3), Sky::Overcast);
        assert_eq!(Sky::of(96), Sky::Thunder);
    }
}
