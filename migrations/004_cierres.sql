-- Attendance and daily closings. Nothing stored before is changed.

-- When someone marked the booking as attended, NULL while nobody has. A column
-- instead of a third `estado`: an attended booking still occupies its time and
-- still accepts payments, exactly like any other active one.
ALTER TABLE reserva ADD COLUMN atendida_at TEXT
    CHECK (atendida_at IS NULL OR (length(atendida_at) > 0 AND estado = 'activa'));

-- Bookings of one date in any state. `ix_reserva_activa` skips cancelled ones.
CREATE INDEX ix_reserva_fecha ON reserva (fecha);
-- Payments of one day. All timestamps carry the Lima offset, so the text order
-- is the time order and a day is the range from its date to the next one.
CREATE INDEX ix_pagos_fecha ON pagos (fecha_pago);

-- What the figures of a date were when it was closed. Payments stay only in
-- `pagos`; this is a photograph, never a source for later calculations.
CREATE TABLE cierres_diarios (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    fecha               TEXT NOT NULL UNIQUE CHECK (fecha IS strftime('%Y-%m-%d', fecha)),
    total_recaudado     INTEGER NOT NULL,
    total_efectivo      INTEGER NOT NULL CHECK (total_efectivo >= 0),
    total_yape          INTEGER NOT NULL CHECK (total_yape >= 0),
    total_transferencia INTEGER NOT NULL CHECK (total_transferencia >= 0),
    cantidad_atendidas  INTEGER NOT NULL CHECK (cantidad_atendidas >= 0),
    cantidad_canceladas INTEGER NOT NULL CHECK (cantidad_canceladas >= 0),
    cantidad_pendientes INTEGER NOT NULL CHECK (cantidad_pendientes >= 0),
    -- Price of the bookings of the date: without it, the photograph would miss
    -- one of the figures that were on screen when it was confirmed.
    valor_reservas      INTEGER NOT NULL CHECK (valor_reservas >= 0),
    saldo_pendiente     INTEGER NOT NULL CHECK (saldo_pendiente BETWEEN 0 AND valor_reservas),
    -- Last payment that existed: tells the later ones apart exactly, which a
    -- time with whole seconds cannot do.
    ultimo_pago_id      INTEGER NOT NULL CHECK (ultimo_pago_id >= 0),
    cerrado_at          TEXT NOT NULL CHECK (length(cerrado_at) > 0),
    CHECK (total_recaudado = total_efectivo + total_yape + total_transferencia)
) STRICT;

-- The first trigger stops INSERT OR REPLACE.
CREATE TRIGGER tr_cierres_repetido BEFORE INSERT ON cierres_diarios
WHEN EXISTS (SELECT 1 FROM cierres_diarios WHERE fecha = NEW.fecha OR id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'la jornada ya está cerrada');
END;

CREATE TRIGGER tr_cierres_update BEFORE UPDATE ON cierres_diarios
BEGIN
    SELECT RAISE(ABORT, 'los cierres no se modifican');
END;

CREATE TRIGGER tr_cierres_delete BEFORE DELETE ON cierres_diarios
BEGIN
    SELECT RAISE(ABORT, 'los cierres no se eliminan');
END;
