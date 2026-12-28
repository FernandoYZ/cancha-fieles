-- One person runs the business, so nobody closes a day any more. Income always
-- comes from `pagos`; the closings only repeated it. Dropping the table takes
-- its triggers with it. Bookings, payments and `atendida_at` stay as they are.
DROP TABLE cierres_diarios;
