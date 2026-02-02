-- Vane wardrobe schema: clothing items with local image storage.
-- Each item: ID, name, category, color, material, local image path.
-- SQLite (SQLx).

CREATE TABLE IF NOT EXISTS clothing (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    name TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN (
        'top', 'bottom', 'shoes', 'outerwear', 'accessory', 'other'
    )),
    color TEXT NOT NULL,
    material TEXT,
    image_path TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_clothing_category ON clothing(category);
CREATE INDEX IF NOT EXISTS idx_clothing_created_at ON clothing(created_at);
