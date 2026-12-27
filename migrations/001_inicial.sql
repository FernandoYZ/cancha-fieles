-- Times are minutes since midnight (06:00 = 360, midnight at closing = 1440),
-- so 30-minute steps and overlaps are plain integer checks.
-- Dates are `YYYY-MM-DD`; timestamps are ISO 8601 in Lima time (-05:00).

CREATE TABLE cancha (
    id     INTEGER PRIMARY KEY,
    nombre TEXT NOT NULL UNIQUE CHECK (length(trim(nombre)) > 0),
    estado TEXT NOT NULL DEFAULT 'activa' CHECK (estado IN ('activa', 'inactiva'))
) STRICT;

INSERT INTO cancha (id, nombre) VALUES (1, 'Cancha 1'), (2, 'Cancha 2'), (3, 'Cancha 3');

CREATE TABLE reserva (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    cancha_id     INTEGER NOT NULL REFERENCES cancha (id),
    -- Weekly repetition: id of the first booking of the group, NULL when single.
    serie_id      INTEGER REFERENCES reserva (id),
    responsable   TEXT NOT NULL CHECK (length(trim(responsable)) BETWEEN 1 AND 80),
    fecha         TEXT NOT NULL CHECK (fecha IS strftime('%Y-%m-%d', fecha)),
    hora_inicio   INTEGER NOT NULL CHECK (hora_inicio >= 360 AND hora_inicio % 30 = 0),
    hora_fin      INTEGER NOT NULL CHECK (hora_fin <= 1440 AND hora_fin % 30 = 0),
    observaciones TEXT NOT NULL DEFAULT '' CHECK (length(observaciones) <= 500),
    estado        TEXT NOT NULL DEFAULT 'activa' CHECK (estado IN ('activa', 'cancelada')),
    -- Increases on every change, so an edit made over old data is detected.
    version       INTEGER NOT NULL DEFAULT 1,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    CHECK (hora_fin > hora_inicio)
) STRICT;

-- Week screen (range of dates) and overlap check (one date and court).
CREATE INDEX ix_reserva_activa ON reserva (fecha, cancha_id, hora_inicio) WHERE estado = 'activa';
CREATE INDEX ix_reserva_serie ON reserva (serie_id, fecha) WHERE serie_id IS NOT NULL;

-- Last line of defense: no writer can leave two active bookings overlapping.
CREATE TRIGGER tr_reserva_cruce_insert BEFORE INSERT ON reserva
WHEN NEW.estado = 'activa' AND EXISTS (
    SELECT 1 FROM reserva
    WHERE estado = 'activa' AND fecha = NEW.fecha AND cancha_id = NEW.cancha_id
      AND hora_inicio < NEW.hora_fin AND hora_fin > NEW.hora_inicio
)
BEGIN
    SELECT RAISE(ABORT, 'reserva superpuesta');
END;

CREATE TRIGGER tr_reserva_cruce_update
BEFORE UPDATE OF cancha_id, fecha, hora_inicio, hora_fin, estado ON reserva
WHEN NEW.estado = 'activa' AND EXISTS (
    SELECT 1 FROM reserva
    WHERE estado = 'activa' AND fecha = NEW.fecha AND cancha_id = NEW.cancha_id
      AND hora_inicio < NEW.hora_fin AND hora_fin > NEW.hora_inicio
      AND id <> NEW.id
)
BEGIN
    SELECT RAISE(ABORT, 'reserva superpuesta');
END;
