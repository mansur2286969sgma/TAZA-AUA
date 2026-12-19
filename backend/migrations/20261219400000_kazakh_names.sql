-- Official Kazakh names of the cities and their regions.
ALTER TABLE cities ADD COLUMN name_kk TEXT NOT NULL DEFAULT '';
ALTER TABLE cities ADD COLUMN region_kk TEXT NOT NULL DEFAULT '';

UPDATE cities SET
  name_kk = CASE slug
    WHEN 'astana'        THEN 'Астана'
    WHEN 'almaty'        THEN 'Алматы'
    WHEN 'shymkent'      THEN 'Шымкент'
    WHEN 'karaganda'     THEN 'Қарағанды'
    WHEN 'temirtau'      THEN 'Теміртау'
    WHEN 'petropavlovsk' THEN 'Петропавл'
    WHEN 'pavlodar'      THEN 'Павлодар'
    WHEN 'ekibastuz'     THEN 'Екібастұз'
    WHEN 'oskemen'       THEN 'Өскемен'
    WHEN 'semey'         THEN 'Семей'
    WHEN 'aktobe'        THEN 'Ақтөбе'
    WHEN 'atyrau'        THEN 'Атырау'
    WHEN 'aktau'         THEN 'Ақтау'
    WHEN 'oral'          THEN 'Орал'
    WHEN 'kostanay'      THEN 'Қостанай'
    WHEN 'kyzylorda'     THEN 'Қызылорда'
    WHEN 'taraz'         THEN 'Тараз'
    WHEN 'zhezkazgan'    THEN 'Жезқазған'
    ELSE name END,
  region_kk = CASE slug
    WHEN 'astana'        THEN 'Астана'
    WHEN 'almaty'        THEN 'Алматы'
    WHEN 'shymkent'      THEN 'Шымкент'
    WHEN 'karaganda'     THEN 'Қарағанды облысы'
    WHEN 'temirtau'      THEN 'Қарағанды облысы'
    WHEN 'petropavlovsk' THEN 'Солтүстік Қазақстан облысы'
    WHEN 'pavlodar'      THEN 'Павлодар облысы'
    WHEN 'ekibastuz'     THEN 'Павлодар облысы'
    WHEN 'oskemen'       THEN 'Шығыс Қазақстан облысы'
    WHEN 'semey'         THEN 'Абай облысы'
    WHEN 'aktobe'        THEN 'Ақтөбе облысы'
    WHEN 'atyrau'        THEN 'Атырау облысы'
    WHEN 'aktau'         THEN 'Маңғыстау облысы'
    WHEN 'oral'          THEN 'Батыс Қазақстан облысы'
    WHEN 'kostanay'      THEN 'Қостанай облысы'
    WHEN 'kyzylorda'     THEN 'Қызылорда облысы'
    WHEN 'taraz'         THEN 'Жамбыл облысы'
    WHEN 'zhezkazgan'    THEN 'Ұлытау облысы'
    ELSE region END;
