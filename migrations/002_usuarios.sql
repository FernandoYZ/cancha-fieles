-- People who can open the system. All of them can do the same things.
CREATE TABLE usuario (
    -- AUTOINCREMENT: the id of a removed user is never given to another one.
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre     TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(nombre)) BETWEEN 1 AND 40),
    -- Argon2id hash in PHC format, never the password itself.
    clave      TEXT NOT NULL CHECK (clave LIKE '$argon2id$%'),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;
