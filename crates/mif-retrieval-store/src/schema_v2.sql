CREATE TABLE doc_changes (build INTEGER NOT NULL, ord INTEGER NOT NULL, at TEXT NOT NULL,
  doc_id TEXT NOT NULL, acl_scope TEXT NOT NULL, change TEXT NOT NULL, PRIMARY KEY (build, ord));
CREATE INDEX doc_changes_scope ON doc_changes (acl_scope, build, ord);
INSERT INTO index_meta (key, value) VALUES
  ('change_log', lower(hex(randomblob(8)))), ('build', '0'), ('dropped', '0');
