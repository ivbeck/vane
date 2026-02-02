import { useState, useCallback } from "react";
import { Sparkles, Loader2 } from "lucide-react";
import { WeatherWidget } from "../components/WeatherWidget";
import { api, type Outfit, type Weather } from "../lib/api";

const OCCASIONS = ["work", "date", "gym", "casual"];

export function Dashboard() {
  const [occasion, setOccasion] = useState("casual");
  const [outfit, setOutfit] = useState<Outfit | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [localWeather, setLocalWeather] = useState<Weather | null>(null);

  const handleWeather = useCallback((weather: Weather) => {
    setLocalWeather(weather);
  }, []);

  const handleSuggest = async () => {
    setLoading(true);
    setError(null);
    setOutfit(null);
    try {
      const result = await api.stylist.suggestOutfit({
        occasion,
        ...(localWeather && {
          temp_c: localWeather.temp_c ?? undefined,
          rain: localWeather.rain,
          wind_mps: localWeather.wind_mps ?? undefined,
        }),
      });
      setOutfit(result);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Failed to get suggestion");
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-stone-900">Dashboard</h1>
        <p className="text-stone-600 mt-1">
          Your outfit suggestion and local weather.
        </p>
      </div>

      <section className="rounded-xl border border-stone-200 bg-white p-6 shadow-sm">
        <div className="flex items-center gap-2 text-stone-700 mb-4">
          <Sparkles size={20} />
          <h2 className="text-lg font-medium">Outfit of the Day</h2>
        </div>

        <div className="flex flex-wrap items-center gap-3 mb-4">
          <label className="text-sm font-medium text-stone-700">Occasion</label>
          <select
            value={occasion}
            onChange={(e) => setOccasion(e.target.value)}
            className="rounded-lg border border-stone-300 px-3 py-2 text-sm"
          >
            {OCCASIONS.map((c) => (
              <option key={c} value={c}>
                {c}
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={handleSuggest}
            disabled={loading}
            className="inline-flex items-center gap-2 rounded-lg bg-stone-900 px-4 py-2 text-sm font-medium text-white hover:bg-stone-800 disabled:opacity-50 transition-colors"
          >
            {loading ? (
              <Loader2 size={18} className="animate-spin" />
            ) : (
              <Sparkles size={18} />
            )}
            {loading ? "Thinking…" : "Get suggestion"}
          </button>
        </div>

        {error && (
          <div className="mb-4 rounded-lg bg-red-50 border border-red-200 px-4 py-2 text-sm text-red-800">
            {error}
          </div>
        )}

        {outfit && (
          <div className="rounded-lg bg-stone-100/80 p-4 space-y-3">
            {outfit.note && (
              <p className="text-sm text-stone-600 italic">{outfit.note}</p>
            )}
            {outfit.items.length === 0 ? (
              <p className="text-sm text-stone-500">No items selected.</p>
            ) : (
              <ul className="space-y-2">
                {outfit.items.map((item) => (
                  <li
                    key={item.id}
                    className="flex items-baseline gap-2 text-sm"
                  >
                    <span className="font-medium text-stone-900">
                      {item.name}
                    </span>
                    <span className="text-stone-500">
                      {item.category} · {item.color}
                    </span>
                    {item.reasoning && (
                      <span className="text-stone-500 text-xs">
                        — {item.reasoning}
                      </span>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}

        {!outfit && !loading && !error && (
          <div className="min-h-[80px] flex items-center justify-center rounded-lg bg-stone-100/50 text-stone-500 text-sm">
            Pick an occasion and click “Get suggestion” (uses your local weather
            when available; requires Ollama with e.g. llama3.2).
          </div>
        )}
      </section>

      <WeatherWidget onWeather={handleWeather} />
    </div>
  );
}
