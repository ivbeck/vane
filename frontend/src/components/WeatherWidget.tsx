import { Cloud, Thermometer, Wind, Droplets } from "lucide-react";

/**
 * Weather widget — shows current local conditions.
 * Backend weather API will be wired later; placeholder UI for now.
 */
export function WeatherWidget() {
  return (
    <section className="rounded-xl border border-stone-200 bg-white p-4 shadow-sm">
      <div className="flex items-center gap-2 text-stone-600 mb-3">
        <Cloud size={18} />
        <span className="text-sm font-medium">Weather</span>
      </div>
      <div className="grid grid-cols-3 gap-3 text-sm">
        <div className="flex items-center gap-2">
          <Thermometer size={16} className="text-amber-500" />
          <span>— °C</span>
        </div>
        <div className="flex items-center gap-2">
          <Droplets size={16} className="text-sky-500" />
          <span>— %</span>
        </div>
        <div className="flex items-center gap-2">
          <Wind size={16} className="text-stone-400" />
          <span>— m/s</span>
        </div>
      </div>
      <p className="text-xs text-stone-500 mt-2">Connect weather API to see live data.</p>
    </section>
  );
}
