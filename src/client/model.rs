use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct WeatherResponse {
    pub location: Location,
    pub current: CurrentWeather,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Location {
    pub name: String,
    pub region: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
    pub localtime: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CurrentWeather {
    pub temp_c: f64,
    pub temp_f: f64,
    pub humidity: u32,
    pub condition: Condition,
    pub wind_kph: f64,
    pub wind_mph: f64,
    pub wind_dir: String,
    pub pressure_mb: f64,
    pub feelslike_c: f64,
    pub feelslike_f: f64,
    pub uv: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Condition {
    pub text: String,
    pub icon: String,
    pub code: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForecastResponse {
    pub location: Location,
    pub forecast: Forecast,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Forecast {
    pub forecastday: Vec<ForecastDay>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ForecastDay {
    pub date: String,
    pub day: DayForecast,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DayForecast {
    pub maxtemp_c: f64,
    pub maxtemp_f: f64,
    pub mintemp_c: f64,
    pub mintemp_f: f64,
    pub avgtemp_c: f64,
    pub avgtemp_f: f64,
    pub maxwind_kph: f64,
    pub maxwind_mph: f64,
    pub totalprecip_mm: f64,
    pub avghumidity: u32,
    pub daily_chance_of_rain: u32,
    pub condition: Condition,
    pub uv: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LocationResponse {
    pub id: i64,
    pub name: String,
    pub region: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

// Output models for tools

#[derive(Debug, Clone, Serialize)]
pub struct WeatherResult {
    pub city: String,
    pub country: String,
    pub temperature: f64,
    pub unit: String,
    pub humidity: u32,
    pub condition: String,
    pub wind_speed: f64,
    pub wind_unit: String,
    pub wind_direction: String,
    pub feels_like: f64,
    pub uv_index: f64,
    pub local_time: String,
}

impl WeatherResult {
    pub fn from_response(response: WeatherResponse, unit: &str) -> Self {
        let is_celsius = unit.eq_ignore_ascii_case("celsius");
        Self {
            city: response.location.name,
            country: response.location.country,
            temperature: if is_celsius {
                response.current.temp_c
            } else {
                response.current.temp_f
            },
            unit: if is_celsius { "°C" } else { "°F" }.to_string(),
            humidity: response.current.humidity,
            condition: response.current.condition.text,
            wind_speed: if is_celsius {
                response.current.wind_kph
            } else {
                response.current.wind_mph
            },
            wind_unit: if is_celsius { "km/h" } else { "mph" }.to_string(),
            wind_direction: response.current.wind_dir,
            feels_like: if is_celsius {
                response.current.feelslike_c
            } else {
                response.current.feelslike_f
            },
            uv_index: response.current.uv,
            local_time: response.location.localtime,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ForecastResult {
    pub city: String,
    pub country: String,
    pub forecasts: Vec<DayForecastResult>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayForecastResult {
    pub date: String,
    pub high: f64,
    pub low: f64,
    pub unit: String,
    pub condition: String,
    pub humidity: u32,
    pub chance_of_rain: u32,
    pub uv_index: f64,
}

impl ForecastResult {
    pub fn from_response(response: ForecastResponse, unit: &str) -> Self {
        let is_celsius = unit.eq_ignore_ascii_case("celsius");
        Self {
            city: response.location.name,
            country: response.location.country,
            forecasts: response
                .forecast
                .forecastday
                .into_iter()
                .map(|day| DayForecastResult {
                    date: day.date,
                    high: if is_celsius {
                        day.day.maxtemp_c
                    } else {
                        day.day.maxtemp_f
                    },
                    low: if is_celsius {
                        day.day.mintemp_c
                    } else {
                        day.day.mintemp_f
                    },
                    unit: if is_celsius { "°C" } else { "°F" }.to_string(),
                    condition: day.day.condition.text,
                    humidity: day.day.avghumidity,
                    chance_of_rain: day.day.daily_chance_of_rain,
                    uv_index: day.day.uv,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LocationResult {
    pub name: String,
    pub region: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
}

impl From<LocationResponse> for LocationResult {
    fn from(loc: LocationResponse) -> Self {
        Self {
            name: loc.name,
            region: loc.region,
            country: loc.country,
            latitude: loc.lat,
            longitude: loc.lon,
        }
    }
}
