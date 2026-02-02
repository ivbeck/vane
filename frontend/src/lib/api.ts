/**
 * Vane frontend — API client for the backend (Axum on port 3000).
 */

const API_BASE = import.meta.env.VITE_API_URL ?? "http://127.0.0.1:3000";

export async function healthCheck(): Promise<boolean> {
  try {
    const res = await fetch(`${API_BASE}/health`);
    return res.ok;
  } catch {
    return false;
  }
}

export interface Clothing {
  id: number;
  name: string;
  category: string;
  color: string;
  material: string | null;
  image_path: string;
  created_at: string;
  updated_at: string;
}

export interface CreateClothingBody {
  name: string;
  category: string;
  color: string;
  material?: string | null;
  image_path: string;
}

export interface SuggestOutfitBody {
  occasion: string;
  temp_c?: number;
  rain?: boolean;
  wind_mps?: number;
}

export interface OutfitItem {
  id: number;
  name: string;
  category: string;
  color: string;
  reasoning?: string;
}

export interface Outfit {
  items: OutfitItem[];
  note?: string;
}

export interface Weather {
  temp_c: number | null;
  rain: boolean;
  wind_mps: number | null;
  humidity_pct: number | null;
}

async function request<T>(
  path: string,
  options?: RequestInit & { parseJson?: boolean }
): Promise<T> {
  const { parseJson = true, ...init } = options ?? {};
  const res = await fetch(`${API_BASE}${path}`, {
    headers: { "Content-Type": "application/json", ...init.headers },
    ...init,
  });
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || `HTTP ${res.status}`);
  }
  if (!parseJson || res.status === 204) return undefined as T;
  return res.json() as Promise<T>;
}

export const clothingApi = {
  list: () => request<Clothing[]>("/clothing"),
  get: (id: number) => request<Clothing>(`/clothing/${id}`),
  create: (body: CreateClothingBody) =>
    request<{ id: number }>("/clothing", { method: "POST", body: JSON.stringify(body) }),
  update: (id: number, body: Partial<CreateClothingBody>) =>
    request<void>(`/clothing/${id}`, { method: "PATCH", body: JSON.stringify(body), parseJson: false }),
  delete: (id: number) =>
    request<void>(`/clothing/${id}`, { method: "DELETE", parseJson: false }),
};

export const stylistApi = {
  suggestOutfit: (body: SuggestOutfitBody) =>
    request<Outfit>("/suggest_outfit", { method: "POST", body: JSON.stringify(body) }),
};

export async function getWeather(params?: { lat?: number; lon?: number }): Promise<Weather> {
  const search = params?.lat != null && params?.lon != null
    ? `?lat=${params.lat}&lon=${params.lon}`
    : "";
  return request<Weather>(`/weather${search}`);
}

/** Open-Meteo geocoding (free, no API key). Returns places matching the query. */
export interface GeocodeResult {
  id: number;
  name: string;
  latitude: number;
  longitude: number;
  country: string;
  admin1?: string;
}

const GEOCODE_URL = "https://geocoding-api.open-meteo.com/v1/search";

export async function geocodeCity(query: string): Promise<GeocodeResult[]> {
  const q = query.trim();
  if (!q) return [];
  const res = await fetch(
    `${GEOCODE_URL}?name=${encodeURIComponent(q)}&count=8&language=en&format=json`
  );
  if (!res.ok) throw new Error("Geocoding failed");
  const data = (await res.json()) as { results?: GeocodeResult[] };
  return data.results ?? [];
}

/** Upload an image file; returns { path } (e.g. "uploads/xxx.jpg") for use as image_path. */
export async function uploadImage(file: File): Promise<{ path: string }> {
  const form = new FormData();
  form.append("file", file);
  const res = await fetch(`${API_BASE}/uploads`, {
    method: "POST",
    body: form,
  });
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || `Upload failed: ${res.status}`);
  }
  return res.json();
}

/** Full URL for an uploaded image path (e.g. "uploads/xxx.jpg"). */
export function imageUrl(path: string): string {
  if (!path) return "";
  if (path.startsWith("http")) return path;
  const base = API_BASE.replace(/\/$/, "");
  const p = path.startsWith("/") ? path : `/${path}`;
  return `${base}${p}`;
}

export const api = {
  base: API_BASE,
  health: healthCheck,
  clothing: clothingApi,
  stylist: stylistApi,
  getWeather,
  geocodeCity,
  uploadImage,
  imageUrl,
};
