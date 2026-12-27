-- Prices and payments. Amounts are whole cents of sol (S/40 = 4000).

-- Nullable only because SQLite cannot add a NOT NULL column without a default,
-- and a default would hide a missing price: the triggers below require it.
ALTER TABLE reserva ADD COLUMN precio_total INTEGER CHECK (precio_total > 0);

-- Existing bookings, cancelled ones included, get the price of their own time:
-- S/20 per half hour until 18:00 (minute 1080) and S/25 afterwards. This is a
-- snapshot of the rates of this version; the program computes later prices.
UPDATE reserva SET precio_total =
      max(0, min(hora_fin, 1080) - hora_inicio) / 30 * 2000
    + max(0, hora_fin - max(hora_inicio, 1080)) / 30 * 2500;

CREATE TABLE pagos (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    reserva_id  INTEGER NOT NULL REFERENCES reserva (id),
    monto       INTEGER NOT NULL CHECK (monto > 0),
    metodo_pago TEXT NOT NULL CHECK (metodo_pago IN ('efectivo', 'yape', 'transferencia')),
    -- ISO 8601 in Lima time, like the other timestamps.
    fecha_pago  TEXT NOT NULL CHECK (length(fecha_pago) > 0),
    observacion TEXT NOT NULL DEFAULT '' CHECK (length(observacion) <= 200)
) STRICT;

CREATE INDEX ix_pagos_reserva ON pagos (reserva_id);

CREATE TRIGGER tr_reserva_precio_insert BEFORE INSERT ON reserva
WHEN NEW.precio_total IS NULL
BEGIN
    SELECT RAISE(ABORT, 'reserva sin precio');
END;

CREATE TRIGGER tr_reserva_precio_update BEFORE UPDATE OF precio_total ON reserva
BEGIN
    SELECT RAISE(ABORT, 'reserva sin precio') WHERE NEW.precio_total IS NULL;
    SELECT RAISE(ABORT, 'precio menor que lo pagado')
    WHERE NEW.precio_total < (SELECT COALESCE(SUM(monto), 0) FROM pagos WHERE reserva_id = NEW.id);
END;

CREATE TRIGGER tr_pagos_insert BEFORE INSERT ON pagos
BEGIN
    SELECT RAISE(ABORT, 'la reserva está cancelada')
    FROM reserva WHERE id = NEW.reserva_id AND estado = 'cancelada';
    SELECT RAISE(ABORT, 'el pago supera el precio')
    FROM reserva WHERE id = NEW.reserva_id AND precio_total < NEW.monto
        + (SELECT COALESCE(SUM(monto), 0) FROM pagos WHERE reserva_id = NEW.reserva_id);
END;

-- The history only grows. The first trigger stops INSERT OR REPLACE.
CREATE TRIGGER tr_pagos_repetido BEFORE INSERT ON pagos
WHEN EXISTS (SELECT 1 FROM pagos WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'los pagos no se modifican');
END;

CREATE TRIGGER tr_pagos_update BEFORE UPDATE ON pagos
BEGIN
    SELECT RAISE(ABORT, 'los pagos no se modifican');
END;

CREATE TRIGGER tr_pagos_delete BEFORE DELETE ON pagos
BEGIN
    SELECT RAISE(ABORT, 'los pagos no se eliminan');
END;
