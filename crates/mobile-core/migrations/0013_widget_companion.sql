-- The animal on the widget (specs/027-streak-widget). On until it is turned off, also without a row.
ALTER TABLE widget_settings ADD COLUMN show_companion INTEGER NOT NULL DEFAULT 1 CHECK (show_companion IN (0,1));
