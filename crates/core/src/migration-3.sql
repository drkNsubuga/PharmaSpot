-- One small picture for a product. `at` changes with the picture, so screens know when to load it again.
CREATE TABLE product_picture (
  product_id TEXT PRIMARY KEY REFERENCES product, kind TEXT NOT NULL, content BLOB NOT NULL, at INTEGER NOT NULL
) STRICT;
