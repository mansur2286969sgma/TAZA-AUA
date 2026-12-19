ALTER TABLE cities ADD COLUMN region_en TEXT NOT NULL DEFAULT '';

UPDATE cities SET region_en = CASE slug
  WHEN 'astana'        THEN 'Astana'
  WHEN 'almaty'        THEN 'Almaty'
  WHEN 'shymkent'      THEN 'Shymkent'
  WHEN 'karaganda'     THEN 'Karaganda Region'
  WHEN 'temirtau'      THEN 'Karaganda Region'
  WHEN 'petropavlovsk' THEN 'North Kazakhstan Region'
  WHEN 'pavlodar'      THEN 'Pavlodar Region'
  WHEN 'ekibastuz'     THEN 'Pavlodar Region'
  WHEN 'oskemen'       THEN 'East Kazakhstan Region'
  WHEN 'semey'         THEN 'Abai Region'
  WHEN 'aktobe'        THEN 'Aktobe Region'
  WHEN 'atyrau'        THEN 'Atyrau Region'
  WHEN 'aktau'         THEN 'Mangystau Region'
  WHEN 'oral'          THEN 'West Kazakhstan Region'
  WHEN 'kostanay'      THEN 'Kostanay Region'
  WHEN 'kyzylorda'     THEN 'Kyzylorda Region'
  WHEN 'taraz'         THEN 'Jambyl Region'
  WHEN 'zhezkazgan'    THEN 'Ulytau Region'
  ELSE region END;
