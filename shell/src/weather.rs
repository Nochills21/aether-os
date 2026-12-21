//! Weather: a forecast from Open-Meteo (open-meteo.com), for a place the person
//! picks.
//!
//! What is sent, and when. Nothing is requested until the person presses
//! Search (the typed place name goes to geocoding-api.open-meteo.com) or opens
//! the window with a place already chosen (the place's coordinates go to
//! api.open-meteo.com). The window is the only thing that fetches: with it
//! closed, no request is made. No key or account is used, and no request
//! carries anything about the machine or the person.
//!
//! Transport is the `curl` command, like the extension repository fetch,
//! because this build links no TLS library. The chosen place and the unit are
//! kept in `weather.json` next to the shell's settings. The forecast itself is
//! not stored: an old forecast presented as current would be wrong.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const MAX_BYTES: usize = 256 * 1024;
/// A shown forecast older than this is fetched again while the window is open.
pub const REFRESH_AFTER: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

impl Place {
    /// "Dubai, Dubai, United Arab Emirates" without repeating a region that
    /// equals the name.
    pub fn label(&self) -> String {
        let mut parts = vec![self.name.clone()];
        if !self.region.is_empty() && self.region != self.name {
            parts.push(self.region.clone());
        }
        if !self.country.is_empty() {
            parts.push(self.country.clone());
        }
        parts.join(", ")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    /// ISO date, `2026-12-20`.
    pub date: String,
    pub code: u32,
    pub max: f32,
    pub min: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Forecast {
    pub temp: f32,
    pub feels: f32,
    pub humidity: u32,
    /// km/h.
    pub wind: f32,
    pub code: u32,
    pub is_day: bool,
    /// Local time at the place when the reading was taken, `2026-12-20T09:45`.
    pub time: String,
    pub days: Vec<Day>,
}

/// The WMO weather interpretation code Open-Meteo reports, in words.
pub fn describe(code: u32) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 => "Snowfall",
        77 => "Snow grains",
        80..=82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Unknown conditions",
    }
}

pub fn to_fahrenheit(celsius: f32) -> f32 {
    celsius * 9.0 / 5.0 + 32.0
}

/// Percent-encode everything but unreserved characters, so a place name can
/// never add a query parameter or break the URL.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn search_url(query: &str) -> String {
    format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=6&language=en&format=json", encode(query.trim()))
}

pub fn forecast_url(place: &Place) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5",
        place.lat, place.lon
    )
}

pub fn parse_places(json: &str) -> Result<Vec<Place>, String> {
    let value: Value = serde_json::from_str(json).map_err(|_| "The weather service sent something this shell cannot read.".to_string())?;
    // An empty search has no "results" key at all.
    let results = value.get("results").and_then(Value::as_array).cloned().unwrap_or_default();
    let places: Vec<Place> = results
        .iter()
        .filter_map(|entry| {
            Some(Place {
                name: entry.get("name")?.as_str()?.to_string(),
                region: entry.get("admin1").and_then(Value::as_str).unwrap_or("").to_string(),
                country: entry.get("country").and_then(Value::as_str).unwrap_or("").to_string(),
                lat: entry.get("latitude")?.as_f64()?,
                lon: entry.get("longitude")?.as_f64()?,
            })
        })
        .collect();
    Ok(places)
}

pub fn parse_forecast(json: &str) -> Result<Forecast, String> {
    let value: Value = serde_json::from_str(json).map_err(|_| "The weather service sent something this shell cannot read.".to_string())?;
    if let Some(reason) = value.get("reason").and_then(Value::as_str) {
        return Err(format!("The weather service refused the request: {reason}"));
    }
    let bad = || "The forecast is missing fields this shell needs.".to_string();
    let current = value.get("current").ok_or_else(bad)?;
    let number = |key: &str| current.get(key).and_then(Value::as_f64).ok_or_else(bad);
    let daily = value.get("daily").ok_or_else(bad)?;
    let list = |key: &str| daily.get(key).and_then(Value::as_array).ok_or_else(bad);
    let (dates, codes, maxes, mins) = (list("time")?, list("weather_code")?, list("temperature_2m_max")?, list("temperature_2m_min")?);
    let mut days = Vec::new();
    for index in 0..dates.len().min(codes.len()).min(maxes.len()).min(mins.len()) {
        // A null in the list (a day the model has no value for) skips that day.
        let (Some(date), Some(code), Some(max), Some(min)) = (dates[index].as_str(), codes[index].as_u64(), maxes[index].as_f64(), mins[index].as_f64()) else {
            continue;
        };
        days.push(Day { date: date.to_string(), code: code as u32, max: max as f32, min: min as f32 });
    }
    Ok(Forecast {
        temp: number("temperature_2m")? as f32,
        feels: number("apparent_temperature")? as f32,
        humidity: number("relative_humidity_2m")?.round() as u32,
        wind: number("wind_speed_10m")? as f32,
        code: number("weather_code")? as u32,
        is_day: number("is_day")? >= 0.5,
        time: current.get("time").and_then(Value::as_str).unwrap_or("").to_string(),
        days,
    })
}

/// The time part of a local ISO stamp: `2026-12-20T09:45` gives `09:45`.
pub fn clock_of(stamp: &str) -> &str {
    stamp.split('T').nth(1).unwrap_or(stamp)
}

/// Three-letter weekday of an ISO date, or the date itself if it does not parse.
pub fn weekday_of(date: &str) -> String {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").map(|d| d.format("%a").to_string()).unwrap_or_else(|_| date.to_string())
}

fn curl(url: &str) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("Only https addresses are fetched.".into());
    }
    let limit = MAX_BYTES.to_string();
    let output = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--max-time", "15", "--proto", "=https", "--max-filesize", limit.as_str(), url])
        .output()
        .map_err(|error| format!("curl could not start: {error}"))?;
    if !output.status.success() {
        return Err("Could not reach the weather service. Check the network connection.".into());
    }
    if output.stdout.len() > MAX_BYTES {
        return Err("The weather service sent more data than expected.".into());
    }
    String::from_utf8(output.stdout).map_err(|_| "The weather service sent text this shell cannot read.".to_string())
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    place: Option<Place>,
    #[serde(default)]
    fahrenheit: bool,
}

enum Message {
    Places(Result<Vec<Place>, String>),
    Forecast(Place, Result<Forecast, String>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Idle,
    Searching,
    Loading,
    /// Something to tell the person, in plain words.
    Notice(String),
}

pub struct Weather {
    pub place: Option<Place>,
    pub forecast: Option<Forecast>,
    pub results: Vec<Place>,
    pub query: String,
    pub status: Status,
    pub fahrenheit: bool,
    pub searched: bool,
    pub fetched_at: Option<Instant>,
    path: Option<PathBuf>,
    rx: Option<Receiver<Message>>,
}

impl Weather {
    /// Load the saved place and unit. A missing or damaged file is a fresh start.
    pub fn load(config_dir: Option<&Path>) -> Self {
        let path = config_dir.map(|dir| dir.join("weather.json"));
        let saved: Saved = path.as_deref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        Self {
            place: saved.place,
            forecast: None,
            results: Vec::new(),
            query: String::new(),
            status: Status::Idle,
            fahrenheit: saved.fahrenheit,
            searched: false,
            fetched_at: None,
            path,
            rx: None,
        }
    }

    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        let saved = Saved { place: self.place.clone(), fahrenheit: self.fahrenheit };
        let Ok(text) = serde_json::to_string_pretty(&saved) else { return };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let temp = path.with_extension("json.tmp");
        if std::fs::write(&temp, text).is_ok() {
            let _ = std::fs::rename(&temp, path);
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self.status, Status::Searching | Status::Loading)
    }

    /// Ask the geocoding service for places matching the typed name.
    pub fn search(&mut self, ctx: &eframe::egui::Context) {
        let query = self.query.trim().to_string();
        if query.chars().count() < 2 {
            self.status = Status::Notice("Type at least two letters of a city name.".into());
            return;
        }
        if self.busy() {
            return;
        }
        self.status = Status::Searching;
        self.searched = true;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = curl(&search_url(&query)).and_then(|body| parse_places(&body));
            let _ = tx.send(Message::Places(result));
            ctx.request_repaint();
        });
    }

    /// Choose a place from the search results and load its forecast.
    pub fn choose(&mut self, place: Place, ctx: &eframe::egui::Context) {
        self.place = Some(place);
        self.results.clear();
        self.searched = false;
        self.forecast = None;
        self.save();
        self.refresh(ctx);
    }

    /// Fetch the forecast for the chosen place.
    pub fn refresh(&mut self, ctx: &eframe::egui::Context) {
        let Some(place) = self.place.clone() else { return };
        if self.busy() {
            return;
        }
        self.status = Status::Loading;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = curl(&forecast_url(&place)).and_then(|body| parse_forecast(&body));
            let _ = tx.send(Message::Forecast(place, result));
            ctx.request_repaint();
        });
    }

    /// Forget the place, so the window asks again.
    pub fn change_place(&mut self) {
        self.place = None;
        self.forecast = None;
        self.fetched_at = None;
        self.results.clear();
        self.searched = false;
        self.status = Status::Idle;
        self.save();
    }

    pub fn set_fahrenheit(&mut self, on: bool) {
        self.fahrenheit = on;
        self.save();
    }

    /// Take a finished answer, and start a refresh when the shown forecast has
    /// gone stale. Called every frame the window is drawn.
    pub fn poll(&mut self, ctx: &eframe::egui::Context) {
        if let Some(rx) = &self.rx {
            if let Ok(message) = rx.try_recv() {
                self.rx = None;
                match message {
                    Message::Places(Ok(places)) => {
                        self.status = if places.is_empty() { Status::Notice("No place with that name was found.".into()) } else { Status::Idle };
                        self.results = places;
                    }
                    Message::Places(Err(why)) => {
                        self.status = Status::Notice(why);
                    }
                    Message::Forecast(place, Ok(forecast)) => {
                        // An answer for a place the person has since left is dropped.
                        if self.place.as_ref() == Some(&place) {
                            self.forecast = Some(forecast);
                            self.fetched_at = Some(Instant::now());
                            self.status = Status::Idle;
                        } else {
                            self.status = Status::Idle;
                        }
                    }
                    Message::Forecast(_, Err(why)) => {
                        self.status = Status::Notice(why);
                    }
                }
            }
        }
        let stale = self.fetched_at.map_or(true, |at| at.elapsed() > REFRESH_AFTER);
        // Retry only from a clean state, so an offline machine is not asked again every frame.
        if self.place.is_some() && stale && !self.busy() && self.status == Status::Idle && self.rx.is_none() {
            self.refresh(ctx);
        }
    }

    /// Temperature in the chosen unit, rounded for display.
    pub fn show_temp(&self, celsius: f32) -> String {
        if self.fahrenheit {
            format!("{:.0}°F", to_fahrenheit(celsius))
        } else {
            format!("{celsius:.0}°C")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Real responses from the two Open-Meteo endpoints, fetched on 2026-12-20.
    const PLACES: &str = r#"{"results":[{"id":292223,"name":"Dubai","latitude":25.07725,"longitude":55.30927,"elevation":24.0,"feature_code":"PPLA","country_code":"AE","admin1_id":292224,"timezone":"Asia/Dubai","population":3790000,"country_id":290557,"country":"United Arab Emirates","admin1":"Dubai"},{"id":6978719,"name":"Dubai","latitude":30.24751,"longitude":103.78073,"elevation":559.0,"feature_code":"MT","country_code":"CN","admin1_id":1794299,"admin2_id":8537504,"timezone":"Asia/Shanghai","country_id":1814991,"country":"China","admin1":"Sichuan","admin2":"Meishan Shi"}],"generationtime_ms":0.9}"#;
    const FORECAST: &str = r#"{"latitude":25.103395,"longitude":55.173298,"generationtime_ms":0.12731552124023438,"utc_offset_seconds":14400,"timezone":"Asia/Dubai","timezone_abbreviation":"GMT+4","elevation":-7.0,"current_units":{"time":"iso8601","interval":"seconds","temperature_2m":"°C","apparent_temperature":"°C","relative_humidity_2m":"%","weather_code":"wmo code","wind_speed_10m":"km/h","is_day":""},"current":{"time":"2026-12-20T09:45","interval":900,"temperature_2m":20.8,"apparent_temperature":17.0,"relative_humidity_2m":50,"weather_code":0,"wind_speed_10m":26.1,"is_day":1},"daily_units":{"time":"iso8601","weather_code":"wmo code","temperature_2m_max":"°C","temperature_2m_min":"°C"},"daily":{"time":["2026-12-20","2026-12-21","2026-12-22","2026-12-23","2026-12-24"],"weather_code":[0,0,0,0,0],"temperature_2m_max":[22.3,23.6,23.2,23.3,23.4],"temperature_2m_min":[19.9,17.0,17.8,17.9,17.1]}}"#;

    #[test]
    fn real_place_search_parses_with_region_and_country() {
        let places = parse_places(PLACES).unwrap();
        assert_eq!(places.len(), 2);
        assert_eq!(places[0].label(), "Dubai, United Arab Emirates", "a region equal to the name is not repeated");
        assert_eq!(places[1].label(), "Dubai, Sichuan, China");
        assert!((places[0].lat - 25.07725).abs() < 1e-9 && (places[0].lon - 55.30927).abs() < 1e-9);
    }

    #[test]
    fn a_search_with_no_match_is_an_empty_list_not_an_error() {
        assert_eq!(parse_places(r#"{"generationtime_ms":0.5}"#).unwrap(), Vec::new());
    }

    #[test]
    fn real_forecast_parses_current_and_five_days() {
        let forecast = parse_forecast(FORECAST).unwrap();
        assert_eq!(forecast.temp, 20.8);
        assert_eq!(forecast.feels, 17.0);
        assert_eq!(forecast.humidity, 50);
        assert_eq!(forecast.wind, 26.1);
        assert_eq!(forecast.code, 0);
        assert!(forecast.is_day);
        assert_eq!(clock_of(&forecast.time), "09:45");
        assert_eq!(forecast.days.len(), 5);
        assert_eq!(forecast.days[1], Day { date: "2026-12-21".into(), code: 0, max: 23.6, min: 17.0 });
        assert_eq!(weekday_of("2026-12-21"), "Mon");
    }

    #[test]
    fn broken_answers_are_errors_with_words() {
        assert!(parse_forecast("not json").unwrap_err().contains("cannot read"));
        assert!(parse_forecast(r#"{"latitude":1}"#).unwrap_err().contains("missing fields"));
        let refused = parse_forecast(r#"{"error":true,"reason":"Latitude must be in range of -90 to 90"}"#).unwrap_err();
        assert!(refused.contains("Latitude must be in range"), "{refused}");
        assert!(parse_places("<html>").is_err());
    }

    #[test]
    fn a_null_day_is_skipped_not_fatal() {
        let body = FORECAST.replace("[22.3,23.6,23.2,23.3,23.4]", "[22.3,null,23.2,23.3,23.4]");
        let forecast = parse_forecast(&body).unwrap();
        assert_eq!(forecast.days.len(), 4);
        assert!(forecast.days.iter().all(|day| day.date != "2026-12-21"));
    }

    #[test]
    fn place_names_cannot_change_the_request() {
        assert_eq!(encode("São Paulo"), "S%C3%A3o%20Paulo");
        assert_eq!(encode("a&b=c#d"), "a%26b%3Dc%23d");
        let url = search_url("  New York  ");
        assert!(url.starts_with("https://geocoding-api.open-meteo.com/v1/search?name=New%20York&count=6"), "{url}");
        assert_eq!(url.matches('&').count(), 3, "only the three fixed parameters follow the name");
    }

    #[test]
    fn forecast_url_carries_only_the_coordinates() {
        let place = Place { name: "Dubai".into(), region: String::new(), country: String::new(), lat: 25.07725, lon: 55.30927 };
        let url = forecast_url(&place);
        assert!(url.starts_with("https://api.open-meteo.com/v1/forecast?latitude=25.0772&longitude=55.3093&"), "{url}");
        assert!(!url.contains("Dubai"));
    }

    #[test]
    fn units_and_descriptions() {
        assert_eq!(to_fahrenheit(0.0), 32.0);
        assert_eq!(to_fahrenheit(100.0), 212.0);
        assert_eq!(describe(0), "Clear sky");
        assert_eq!(describe(63), "Rain");
        assert_eq!(describe(95), "Thunderstorm");
        assert_eq!(describe(1234), "Unknown conditions");
        let mut weather = Weather::load(None);
        assert_eq!(weather.show_temp(20.8), "21°C");
        weather.fahrenheit = true;
        assert_eq!(weather.show_temp(20.8), "69°F");
    }

    #[test]
    fn the_chosen_place_and_unit_survive_a_restart_but_the_forecast_does_not() {
        let dir = std::env::temp_dir().join(format!("aether-weather-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut weather = Weather::load(Some(&dir));
        assert!(weather.place.is_none());
        weather.place = Some(parse_places(PLACES).unwrap().remove(0));
        weather.forecast = Some(parse_forecast(FORECAST).unwrap());
        weather.set_fahrenheit(true);
        let back = Weather::load(Some(&dir));
        assert_eq!(back.place.as_ref().map(|p| p.name.as_str()), Some("Dubai"));
        assert!(back.fahrenheit);
        assert!(back.forecast.is_none(), "an old forecast is never shown as current");
        std::fs::write(dir.join("weather.json"), "{ damaged").unwrap();
        assert!(Weather::load(Some(&dir)).place.is_none(), "a damaged file is a fresh start");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Talks to the real service, so it is not part of the offline gate:
    /// `cargo test --release live_service -- --ignored`.
    #[test]
    #[ignore]
    fn live_service_answers_a_search_and_a_forecast() {
        let places = parse_places(&curl(&search_url("Dubai")).expect("search request")).expect("search parse");
        assert!(places.iter().any(|place| place.country == "United Arab Emirates"), "{places:?}");
        let forecast = parse_forecast(&curl(&forecast_url(&places[0])).expect("forecast request")).expect("forecast parse");
        assert!(forecast.temp > -60.0 && forecast.temp < 65.0, "{}", forecast.temp);
        assert_eq!(forecast.days.len(), 5);
        assert!(forecast.time.contains('T'));
        println!("live: {} {:.1}C {} {}", places[0].label(), forecast.temp, describe(forecast.code), forecast.time);
    }

    #[test]
    fn a_short_search_is_refused_without_a_request() {
        let ctx = eframe::egui::Context::default();
        let mut weather = Weather::load(None);
        weather.query = "a".into();
        weather.search(&ctx);
        assert!(matches!(weather.status, Status::Notice(_)));
        assert!(weather.rx.is_none(), "no thread was started");
    }

    #[test]
    fn changing_the_place_forgets_everything_shown() {
        let mut weather = Weather::load(None);
        weather.place = Some(parse_places(PLACES).unwrap().remove(0));
        weather.forecast = Some(parse_forecast(FORECAST).unwrap());
        weather.change_place();
        assert!(weather.place.is_none() && weather.forecast.is_none() && weather.results.is_empty());
    }
}
