pub mod result;
pub mod weather;

pub use result::ToolCallResult;
pub use weather::{
    GetForecastRequest, GetWeatherRequest, SearchLocationsRequest, WeatherTools,
};
