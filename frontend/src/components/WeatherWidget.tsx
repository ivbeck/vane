import { useEffect, useState, useCallback } from "react";
import {
  Cloud,
  Thermometer,
  Wind,
  Droplets,
  CloudRain,
  MapPin,
  RefreshCw,
  Search,
} from "lucide-react";
import { api, type Weather, type GeocodeResult } from "../lib/api";

const GEOLOCATION_TIMEOUT_MS = 20000;
const GEOLOCATION_MAX_AGE_MS = 60000;

type WeatherWidgetProps = {
  onWeather?: (weather: Weather) => void;
};

/**
 * Weather widget — user's local weather via geolocation or manual city search (Open-Meteo).
 */
export function WeatherWidget({ onWeather }: WeatherWidgetProps) {
  const [weather, setWeather] = useState<Weather | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [locationStatus, setLocationStatus] = useState<
    "prompt" | "ok" | "denied" | "error" | "timeout"
  >("prompt");
  const [placeLabel, setPlaceLabel] = useState<string | null>(null);

  const [cityQuery, setCityQuery] = useState("");
  const [geocodeResults, setGeocodeResults] = useState<GeocodeResult[]>([]);
  const [searching, setSearching] = useState(false);
  const [showCitySearch, setShowCitySearch] = useState(false);

  const fetchWeatherByCoords = useCallback(
    (lat: number, lon: number, label: string | null = null) => {
      setLoading(true);
      setError(null);
      api
        .getWeather({ lat, lon })
        .then((w) => {
          setWeather(w);
          setError(null);
          setLocationStatus("ok");
          if (label != null) setPlaceLabel(label);
          onWeather?.(w);
        })
        .catch((e) => {
          setError(e instanceof Error ? e.message : "Failed to load weather");
        })
        .finally(() => setLoading(false));
    },
    [onWeather]
  );

  const fetchLocationAndWeather = useCallback(() => {
    if (!navigator.geolocation) {
      setLocationStatus("error");
      setError("Geolocation not supported");
      setLoading(false);
      setShowCitySearch(true);
      return;
    }

    setLoading(true);
    setError(null);
    setPlaceLabel(null);
    setGeocodeResults([]);

    navigator.geolocation.getCurrentPosition(
      (position) => {
        setLocationStatus("ok");
        setPlaceLabel("Your location");
        const { latitude, longitude } = position.coords;
        fetchWeatherByCoords(latitude, longitude);
      },
      (err: GeolocationPositionError) => {
        setLoading(false);
        setShowCitySearch(true);
        if (err.code === err.PERMISSION_DENIED) {
          setLocationStatus("denied");
          setError("Location denied — allow access or enter a city below.");
        } else if (err.code === err.POSITION_UNAVAILABLE) {
          setLocationStatus("error");
          setError("Location unavailable. Enter a city below.");
        } else if (err.code === err.TIMEOUT) {
          setLocationStatus("timeout");
          setError("Location timed out. Enter a city below.");
        } else {
          setLocationStatus("error");
          setError(err.message || "Could not get location. Enter a city below.");
        }
      },
      {
        enableHighAccuracy: false,
        timeout: GEOLOCATION_TIMEOUT_MS,
        maximumAge: GEOLOCATION_MAX_AGE_MS,
      }
    );
  }, [fetchWeatherByCoords]);

  useEffect(() => {
    const t = setTimeout(() => fetchLocationAndWeather(), 0);
    return () => clearTimeout(t);
  }, [fetchLocationAndWeather]);

  const handleSearchCity = async () => {
    const q = cityQuery.trim();
    if (!q) return;
    setSearching(true);
    setGeocodeResults([]);
    try {
      const results = await api.geocodeCity(q);
      setGeocodeResults(results);
    } catch {
      setGeocodeResults([]);
    } finally {
      setSearching(false);
    }
  };

  const handleSelectPlace = (place: GeocodeResult) => {
    const label = `${place.name}, ${place.country}`;
    setPlaceLabel(label);
    setGeocodeResults([]);
    setCityQuery("");
    setShowCitySearch(false);
    fetchWeatherByCoords(place.latitude, place.longitude, label);
  };

  const showManualEntry = showCitySearch || error || !!weather;

  return (
    <section className="rounded-xl border border-stone-200 bg-white p-4 shadow-sm">
      <div className="flex items-center gap-2 text-stone-600 mb-3">
        <Cloud size={18} />
        <span className="text-sm font-medium">Weather</span>
        {placeLabel && (
          <span className="flex items-center gap-1 text-xs text-stone-500">
            <MapPin size={12} />
            {placeLabel}
          </span>
        )}
      </div>

      {loading && !weather && (
        <p className="text-sm text-stone-500">
          Getting your location… (up to {GEOLOCATION_TIMEOUT_MS / 1000}s)
        </p>
      )}

      {error && (
        <div className="space-y-2">
          <p className="text-sm text-amber-600">{error}</p>
          {(locationStatus === "timeout" || locationStatus === "error") && (
            <button
              type="button"
              onClick={fetchLocationAndWeather}
              className="inline-flex items-center gap-1.5 rounded-lg border border-stone-300 bg-white px-3 py-1.5 text-sm font-medium text-stone-700 hover:bg-stone-50"
            >
              <RefreshCw size={14} />
              Retry location
            </button>
          )}
        </div>
      )}

      {showManualEntry && (
        <div className="mt-3 pt-3 border-t border-stone-100 space-y-2">
          <p className="text-xs text-stone-500">
            {weather ? "Change location" : "Or enter a city"}
          </p>
          <div className="flex gap-2">
            <input
              type="text"
              placeholder="e.g. Berlin, London"
              value={cityQuery}
              onChange={(e) => setCityQuery(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handleSearchCity()}
              className="flex-1 rounded-lg border border-stone-300 px-3 py-1.5 text-sm"
            />
            <button
              type="button"
              onClick={handleSearchCity}
              disabled={searching || !cityQuery.trim()}
              className="inline-flex items-center gap-1 rounded-lg bg-stone-800 px-3 py-1.5 text-sm font-medium text-white hover:bg-stone-700 disabled:opacity-50"
            >
              <Search size={14} />
              Search
            </button>
          </div>
          {searching && (
            <p className="text-xs text-stone-500">Searching…</p>
          )}
          {geocodeResults.length > 0 && (
            <ul className="mt-1 rounded-lg border border-stone-200 divide-y divide-stone-100 max-h-40 overflow-y-auto">
              {geocodeResults.map((place) => (
                <li key={place.id}>
                  <button
                    type="button"
                    onClick={() => handleSelectPlace(place)}
                    className="w-full text-left px-3 py-2 text-sm hover:bg-stone-50 flex justify-between"
                  >
                    <span className="font-medium text-stone-900">{place.name}</span>
                    <span className="text-stone-500">
                      {place.admin1 ? `${place.admin1}, ` : ""}
                      {place.country}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}

      {!loading && !error && weather && (
        <div className="grid grid-cols-3 gap-3 text-sm">
          <div className="flex items-center gap-2">
            <Thermometer size={16} className="text-amber-500" />
            <span>
              {weather.temp_c != null
                ? `${Math.round(weather.temp_c)} °C`
                : "—"}
            </span>
          </div>
          <div className="flex items-center gap-2">
            {weather.rain ? (
              <CloudRain size={16} className="text-sky-500" />
            ) : (
              <Droplets size={16} className="text-sky-500" />
            )}
            <span>
              {weather.rain
                ? "Rain"
                : weather.humidity_pct != null
                ? `${weather.humidity_pct}%`
                : "—"}
            </span>
          </div>
          <div className="flex items-center gap-2">
            <Wind size={16} className="text-stone-400" />
            <span>
              {weather.wind_mps != null
                ? `${weather.wind_mps.toFixed(1)} m/s`
                : "—"}
            </span>
          </div>
        </div>
      )}
    </section>
  );
}
