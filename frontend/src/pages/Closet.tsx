import { useEffect, useState } from "react";
import { Shirt, Plus, Trash2 } from "lucide-react";
import { api, type Clothing, type CreateClothingBody } from "../lib/api";

const CATEGORIES = ["top", "bottom", "shoes", "outerwear", "accessory", "other"];

export function Closet() {
  const [items, setItems] = useState<Clothing[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [showForm, setShowForm] = useState(false);
  const [form, setForm] = useState<CreateClothingBody>({
    name: "",
    category: "top",
    color: "",
    material: "",
    image_path: "",
  });
  const [uploading, setUploading] = useState(false);
  const [imagePreview, setImagePreview] = useState<string | null>(null);

  const fetchList = async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await api.clothing.list();
      setItems(list);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Failed to load closet");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    fetchList();
  }, []);

  const handleFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setError(null);
    setUploading(true);
    try {
      const { path } = await api.uploadImage(file);
      setForm((f) => ({ ...f, image_path: path }));
      setImagePreview(api.imageUrl(path));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Upload failed");
    } finally {
      setUploading(false);
      e.target.value = "";
    }
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.clothing.create({
        ...form,
        material: form.material || null,
      });
      setForm({ name: "", category: "top", color: "", material: "", image_path: "" });
      setImagePreview(null);
      setShowForm(false);
      fetchList();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Failed to add item");
    }
  };

  const handleDelete = async (id: number) => {
    if (!confirm("Delete this item?")) return;
    setError(null);
    try {
      await api.clothing.delete(id);
      fetchList();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Failed to delete");
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-semibold text-stone-900">Closet</h1>
          <p className="text-stone-600 mt-1">Your wardrobe items. Upload and manage clothes.</p>
        </div>
        <button
          type="button"
          onClick={() => setShowForm(true)}
          className="inline-flex items-center gap-2 rounded-lg bg-stone-900 px-4 py-2 text-sm font-medium text-white hover:bg-stone-800 transition-colors"
        >
          <Plus size={18} />
          Add item
        </button>
      </div>

      {error && (
        <div className="rounded-lg bg-red-50 border border-red-200 px-4 py-2 text-sm text-red-800">
          {error}
        </div>
      )}

      {showForm && (
        <div className="rounded-xl border border-stone-200 bg-white p-6 shadow-sm">
          <h2 className="text-lg font-medium text-stone-900 mb-4">New item</h2>
          <form onSubmit={handleCreate} className="space-y-4 max-w-md">
            <div>
              <label className="block text-sm font-medium text-stone-700 mb-1">Name</label>
              <input
                type="text"
                required
                value={form.name}
                onChange={(e) => setForm((f) => ({ ...f, name: e.target.value }))}
                className="w-full rounded-lg border border-stone-300 px-3 py-2 text-sm"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-stone-700 mb-1">Category</label>
              <select
                value={form.category}
                onChange={(e) => setForm((f) => ({ ...f, category: e.target.value }))}
                className="w-full rounded-lg border border-stone-300 px-3 py-2 text-sm"
              >
                {CATEGORIES.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-sm font-medium text-stone-700 mb-1">Color</label>
              <input
                type="text"
                required
                value={form.color}
                onChange={(e) => setForm((f) => ({ ...f, color: e.target.value }))}
                className="w-full rounded-lg border border-stone-300 px-3 py-2 text-sm"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-stone-700 mb-1">Material (optional)</label>
              <input
                type="text"
                value={form.material ?? ""}
                onChange={(e) => setForm((f) => ({ ...f, material: e.target.value || null }))}
                className="w-full rounded-lg border border-stone-300 px-3 py-2 text-sm"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-stone-700 mb-1">Image</label>
              <input
                type="file"
                accept="image/jpeg,image/png,image/gif,image/webp"
                onChange={handleFileChange}
                disabled={uploading}
                className="w-full rounded-lg border border-stone-300 px-3 py-2 text-sm file:mr-2 file:rounded file:border-0 file:bg-stone-100 file:px-3 file:py-1 file:text-sm"
              />
              {uploading && <p className="text-xs text-stone-500 mt-1">Uploading…</p>}
              {imagePreview && (
                <div className="mt-2">
                  <img
                    src={imagePreview}
                    alt="Preview"
                    className="h-24 w-24 rounded-lg object-cover border border-stone-200"
                  />
                </div>
              )}
              {!form.image_path && !uploading && (
                <p className="text-xs text-stone-500 mt-1">Pick an image to upload (required).</p>
              )}
            </div>
            <div className="flex gap-2">
              <button
                type="submit"
                disabled={!form.image_path}
                className="rounded-lg bg-stone-900 px-4 py-2 text-sm font-medium text-white hover:bg-stone-800 disabled:opacity-50 disabled:cursor-not-allowed"
              >
                Add
              </button>
              <button
                type="button"
                onClick={() => setShowForm(false)}
                className="rounded-lg border border-stone-300 px-4 py-2 text-sm font-medium text-stone-700 hover:bg-stone-50"
              >
                Cancel
              </button>
            </div>
          </form>
        </div>
      )}

      <div className="rounded-xl border border-stone-200 bg-white shadow-sm overflow-hidden">
        {loading ? (
          <div className="p-8 text-center text-stone-500 text-sm">Loading…</div>
        ) : items.length === 0 ? (
          <div className="flex flex-col items-center justify-center min-h-[200px] text-stone-500 p-8">
            <Shirt size={48} className="mb-3 text-stone-300" />
            <p className="text-sm">No items yet.</p>
            <p className="text-xs mt-1">Add your first clothing item to get started.</p>
          </div>
        ) : (
          <ul className="divide-y divide-stone-200">
            {items.map((item) => (
              <li
                key={item.id}
                className="flex items-center gap-4 px-4 py-3 hover:bg-stone-50/50"
              >
                {item.image_path ? (
                  <img
                    src={api.imageUrl(item.image_path)}
                    alt={item.name}
                    className="h-14 w-14 rounded-lg object-cover border border-stone-200 flex-shrink-0"
                    onError={(e) => {
                      (e.target as HTMLImageElement).style.display = "none";
                    }}
                  />
                ) : (
                  <div className="h-14 w-14 rounded-lg bg-stone-100 border border-stone-200 flex-shrink-0 flex items-center justify-center">
                    <Shirt size={24} className="text-stone-400" />
                  </div>
                )}
                <div className="min-w-0 flex-1">
                  <p className="font-medium text-stone-900 truncate">{item.name}</p>
                  <p className="text-sm text-stone-500">
                    {item.category} · {item.color}
                    {item.material ? ` · ${item.material}` : ""}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => handleDelete(item.id)}
                  className="rounded p-1.5 text-stone-400 hover:bg-red-50 hover:text-red-600 transition-colors"
                  title="Delete"
                >
                  <Trash2 size={18} />
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
