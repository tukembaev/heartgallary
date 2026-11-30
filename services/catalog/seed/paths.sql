-- Style paths on the lesson / practice / exam scheme.
-- Apply after migrations:
--   psql "postgres://heart:heart@localhost:5432/heartgallery" -f services/catalog/seed/paths.sql
-- A path that already has a practice node is left as it is.
-- A stub path with no practice is rebuilt. Then, as an admin:
--   POST /v1/admin/unlocks/allocate

CREATE OR REPLACE FUNCTION pg_temp.seed_style_path(
    p_slug text,
    p_genre text,
    p_title text,
    p_blurb text,
    p_theme text,
    p_sort int,
    p_sections int
) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    style_path_id uuid;
    section_id uuid;
    section_index int;
    node_id uuid;
    last_lesson uuid;
    lesson_ids uuid[] := '{}';
    node_index int;
    kinds text[] := ARRAY['lesson', 'practice', 'lesson', 'practice', 'lesson', 'practice', 'exam'];
    formats text[] := ARRAY['topic', NULL, 'painting', NULL, 'artist', NULL, NULL];
    titles text[] := ARRAY[
        'Урок: тема',
        'Проверка',
        'Урок: картина',
        'Проверка',
        'Урок: автор',
        'Проверка',
        'Итоговый тест'
    ];
    practice_tasks jsonb := '[
        {"type":"whose_brush","from":"source","count":1},
        {"type":"fragment","from":"source","count":1},
        {"type":"true_myth","from":"source","count":1},
        {"type":"signature","from":"source","count":1},
        {"type":"chronology","from":"source","count":1},
        {"type":"odd_one","from":"source","count":1}
    ]'::jsonb;
    exam_tasks jsonb := '[
        {"type":"whose_brush","from":"section","count":2},
        {"type":"fragment","from":"section","count":1},
        {"type":"chronology","from":"section","count":1},
        {"type":"pairs","from":"section","count":1},
        {"type":"true_myth","from":"section","count":2},
        {"type":"curator","from":"section","count":1},
        {"type":"reveal","from":"section","count":1},
        {"type":"odd_one","from":"section","count":1},
        {"type":"signature","from":"section","count":2}
    ]'::jsonb;
BEGIN
    SELECT id INTO style_path_id FROM style_paths WHERE slug = p_slug;
    IF style_path_id IS NULL THEN
        INSERT INTO style_paths (slug, genre_id, title_ru, blurb_ru, map_theme, sort_order)
        VALUES (
            p_slug,
            (SELECT id FROM genres WHERE slug = p_genre),
            p_title,
            p_blurb,
            p_theme,
            p_sort
        )
        RETURNING id INTO style_path_id;
    ELSIF EXISTS (
        SELECT 1 FROM path_nodes n
        JOIN path_sections s ON s.id = n.section_id
        WHERE s.path_id = style_path_id AND n.kind = 'practice'
    ) OR EXISTS (
        SELECT 1 FROM path_nodes n
        JOIN path_sections s ON s.id = n.section_id
        WHERE s.path_id = style_path_id AND n.body_md <> 'Материал готовится'
    ) THEN
        UPDATE style_paths
        SET genre_id = COALESCE(genre_id, (SELECT id FROM genres WHERE slug = p_genre))
        WHERE id = style_path_id
          AND genre_id IS NULL;
        RETURN;
    ELSE
        DELETE FROM path_sections WHERE path_id = style_path_id;
    END IF;

    FOR section_index IN 1..p_sections LOOP
        INSERT INTO path_sections (path_id, position, title_ru)
        VALUES (style_path_id, section_index, 'Раздел ' || section_index)
        RETURNING id INTO section_id;
        lesson_ids := '{}';
        last_lesson := NULL;
        FOR node_index IN 1..7 LOOP
            INSERT INTO path_nodes (
                section_id, position, kind, lesson_format, title_ru, summary_ru, outcomes_ru,
                body_md, duration_min, energy_cost, pass_percent, tasks, source_node_ids
            )
            VALUES (
                section_id,
                node_index,
                kinds[node_index],
                formats[node_index],
                titles[node_index],
                CASE kinds[node_index]
                    WHEN 'lesson' THEN 'Короткий разбор темы раздела.'
                    WHEN 'practice' THEN 'Пять-шесть игр по предыдущему уроку.'
                    ELSE 'Смесь заданий по всему разделу.'
                END,
                ARRAY['Узнать автора и время', 'Узнать, как смотреть на картину'],
                'Материал готовится',
                CASE kinds[node_index] WHEN 'lesson' THEN 6 WHEN 'practice' THEN 8 ELSE 12 END,
                CASE kinds[node_index] WHEN 'practice' THEN 2 WHEN 'exam' THEN 6 ELSE 0 END,
                CASE kinds[node_index] WHEN 'practice' THEN 70 WHEN 'exam' THEN 80 ELSE NULL END,
                CASE kinds[node_index]
                    WHEN 'practice' THEN practice_tasks
                    WHEN 'exam' THEN exam_tasks
                    ELSE '[]'::jsonb
                END,
                CASE kinds[node_index]
                    WHEN 'practice' THEN ARRAY[last_lesson]
                    WHEN 'exam' THEN lesson_ids
                    ELSE '{}'::uuid[]
                END
            )
            RETURNING id INTO node_id;
            IF kinds[node_index] = 'lesson' THEN
                last_lesson := node_id;
                lesson_ids := lesson_ids || node_id;
            END IF;
        END LOOP;
    END LOOP;

    IF NOT EXISTS (SELECT 1 FROM path_reward_tiers WHERE path_id = style_path_id) THEN
        INSERT INTO path_reward_tiers (path_id, position, xp_required, kind, coins, shards, frame, title_ru) VALUES
            (style_path_id, 1, 40, 'coins', 20, 0, NULL, NULL),
            (style_path_id, 2, 180, 'shards', 0, 8, NULL, NULL),
            (style_path_id, 3, 340, 'title', 0, 0, NULL, p_title),
            (style_path_id, 4, 680, 'trail_pack', 0, 0, NULL, NULL);
    END IF;
END;
$$;

SELECT pg_temp.seed_style_path('neobaroque', 'baroque', 'Необарокко', 'Резкий свет, диагональ и крупный жест. Первый раздел пути.', 'curve', 1, 2);
SELECT pg_temp.seed_style_path('impressionism', 'impressionism', 'Импрессионизм', 'Материал готовится', 'drift', 2, 1);
SELECT pg_temp.seed_style_path('cubism', 'cubism', 'Кубизм', 'Материал готовится', 'grid', 3, 1);
SELECT pg_temp.seed_style_path('renaissance', 'renaissance', 'Возрождение', 'Ясный порядок, свет и фигура в рост. Короткий путь по Возрождению.', 'curve', 0, 1);

-- Impressionism copy is filled even when the path already exists.
-- Practice and the exam keep a single task so the flow can be tried quickly.

UPDATE style_paths
SET blurb_ru = 'Свет, мазок и воздух. Короткий путь по импрессионизму.'
WHERE slug = 'impressionism';

UPDATE path_sections
SET title_ru = 'Открытый воздух'
WHERE path_id = (SELECT id FROM style_paths WHERE slug = 'impressionism')
  AND position = 1;

UPDATE path_nodes AS n
SET
    title_ru = v.title_ru,
    body_md = v.body_md,
    questions = v.questions
FROM path_sections s
JOIN style_paths p ON p.id = s.path_id
JOIN (
    VALUES
        (1, 'Свет', $imp1$Импрессионизм собирается в Париже в 1860–1870-е. Молодые художники выходят из мастерской: свет на улице меняется быстрее, чем успевает высохнуть ровная краска, поэтому они кладут короткий мазок и оставляют его видимым.

Контур больше не держит предмет. Тень не чёрная, а синяя или лиловая. Зелень дерева собирается из жёлтых, синих и зелёных касаний, и цвет смешивается, когда вы отходите от холста.

Название закрепилось после выставки 1874 года. Критик Луи Леруа высмеял «Впечатление. Восходящее солнце» Клода Моне. Художники оставили слово себе. На этой тропе смотрите не на сюжет, а на то, как написан свет.$imp1$, '[]'::jsonb),
        (2, 'Кисть', $imp2$Кисть импрессиониста не прячется. Мазок короткий, отдельный, и соседний цвет его не затирает. Если видите ровную эмаль и чёрную тень, это скорее не импрессионизм.$imp2$, '[]'::jsonb),
        (3, 'Утёс в Пурвиле', $imp3$«Прогулка по утёсу в Пурвиле» написана Клодом Моне в 1882 году. Две фигуры стоят на краю травяного обрыва, море уходит вверх почти до середины холста.

Горизонт высокий, и земля не сцена, а полоса цвета на ветру. Трава собрана из коротких зелёных и жёлтых ударов, вода — из синих и бирюзовых. Фигуры маленькие: это не портрет, а масштаб ветра и света.

Смотрите, где мазок меняет направление. На траве он идёт по склону, на море — по горизонтали. Так Моне отделяет твёрдое от воды, не обводя их линией.$imp3$, '[]'::jsonb),
        (4, 'Фрагмент', $imp4$Закройте сюжет и смотрите на кусок. У Моне трава идёт косыми ударами по склону, вода — почти горизонтальными. По одному направлению мазка уже видно, где земля, а где море.$imp4$, '[]'::jsonb),
        (5, 'Клод Моне', $imp5$Клод Моне (1840–1926) возвращается к одному мотиву много раз: пляж, сад, стог, пруд. Ему важно не как место выглядит вообще, а свет этого часа.

В коллекции есть ранняя «Пляж в Сент-Адрессе» (1867), «Красная косынка» (1868), «Прогулка по утёсу в Пурвиле» (1882) и поздние «Кувшинки» (1915). От чёткого берега он приходит к холсту, где вода, цветы и отражение почти неразличимы.

Если сомневаетесь между авторами, ищите серию. Один и тот же вид в другой час — чаще всего Моне.$imp5$, '[]'::jsonb),
        (6, 'Миф', $imp6$Три вещи, которые здесь верны. Мазок остаётся видимым. Тень бывает синей или лиловой, а не чёрной. Моне часто пишет один и тот же вид в другой час.$imp6$, '[]'::jsonb),
        (7, 'Тест', $imp7$Один вопрос по разделу.$imp7$, $impq$[{"prompt":"Кто написал «Прогулку по утёсу в Пурвиле»?","options":[{"id":"monet","label":"Клод Моне"},{"id":"manet","label":"Эдуард Мане"},{"id":"renoir","label":"Пьер Огюст Ренуар"}],"correct_option_id":"monet","explanation":"Это Клод Моне, 1882 год."}]$impq$::jsonb)
) AS v(position, title_ru, body_md, questions) ON TRUE
WHERE n.section_id = s.id
  AND n.position = v.position
  AND p.slug = 'impressionism'
  AND s.position = 1;

DO $fill$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_schema = 'public' AND table_name = 'path_nodes' AND column_name = 'summary_ru'
    ) THEN
        UPDATE path_nodes AS n
        SET
            summary_ru = v.summary_ru,
            outcomes_ru = v.outcomes_ru,
            duration_min = v.duration_min,
            tasks = v.tasks
        FROM path_sections s
        JOIN style_paths p ON p.id = s.path_id
        JOIN (
            VALUES
                (1, 'Импрессионисты пишут, как свет ложится на предмет, а не его контур.', ARRAY['Видимый мазок важнее гладкой поверхности','Тень цветная, а не чёрная','Свет на пленэре меняется быстрее, чем в мастерской']::text[], 4, '[]'::jsonb),
                (2, 'Короткий мазок, который не затирают соседним цветом.', ARRAY['Короткий мазок и цветная тень — приметы импрессионизма']::text[], 2, '[{"type":"whose_brush","from":"source","count":1}]'::jsonb),
                (3, '«Прогулка по утёсу в Пурвиле», Клод Моне, 1882.', ARRAY['Фигуры здесь малы: важен ветер и свет, а не портрет','Море и трава разделены направлением мазка, а не контуром']::text[], 4, '[]'::jsonb),
                (4, 'Направление мазка отделяет землю от воды.', ARRAY['Фрагмент узнаётся по мазку и цвету, не по сюжету целиком']::text[], 2, '[{"type":"fragment","from":"source","count":1}]'::jsonb),
                (5, 'Один мотив, другой час — чаще всего это Моне.', ARRAY['Моне часто пишет один мотив в разном свете','От пляжа 1867 года он приходит к почти беспредметным кувшинкам']::text[], 4, '[]'::jsonb),
                (6, 'Мазок виден, тень цветная, мотив повторяется в другой час.', ARRAY['Моне часто пишет один мотив в разном свете','На утёсе в Пурвиле фигуры малы рядом с морем и ветром','Импрессионистский мазок остаётся видимым']::text[], 2, '[{"type":"true_myth","from":"source","count":1}]'::jsonb),
                (7, 'Один вопрос по всему разделу.', ARRAY['Импрессионизм смотрит на свет и мазок, а не на ровный контур','Моне возвращается к одному виду в разное время дня']::text[], 3, '[{"type":"whose_brush","from":"section","count":1}]'::jsonb)
        ) AS v(position, summary_ru, outcomes_ru, duration_min, tasks) ON TRUE
        WHERE n.section_id = s.id
          AND n.position = v.position
          AND p.slug = 'impressionism'
          AND s.position = 1;
    END IF;
END
$fill$;

-- Neobaroque, section 1: six study nodes (three lessons and three checks).
-- The exam stays a single question so the section can be finished.

UPDATE style_paths
SET blurb_ru = 'Резкий свет, диагональ и крупный жест. Короткий путь по барокко.'
WHERE slug = 'neobaroque';

UPDATE path_sections
SET title_ru = 'Свет из темноты'
WHERE path_id = (SELECT id FROM style_paths WHERE slug = 'neobaroque')
  AND position = 1;

UPDATE path_nodes AS n
SET
    title_ru = v.title_ru,
    body_md = v.body_md,
    questions = v.questions,
    artwork_ids = v.artwork_ids
FROM path_sections s
JOIN style_paths p ON p.id = s.path_id
JOIN (
    VALUES
        (1, 'Свет', $neo1$Барокко в этом каталоге — итальянская, фландрская, испанская и французская живопись XVII века. Свет выхватывает лицо, руку или белую ткань из почти чёрного фона. Тело разворачивается по диагонали, а не стоит спокойной пирамидой, как в Возрождении.

Красный и золото спорят с тенью. Бархат, латы и кожа написаны плотно, жест читается издалека. Даже тихий сюжет похож на остановленный миг театра.

Голландские комнаты того же века сюда не входят: там свет тише, чаще из окна, и пафоса меньше. Если видите лимон, стекло и серую стену, это другой стиль. Здесь ищите вспышку на теле и тёмный провал вокруг.$neo1$, '[]'::jsonb, ARRAY['79af1e4f-dd0f-5085-8326-88583c60dd50'::uuid, '4b823165-060b-5b73-8595-a3017cd02b32'::uuid, 'cec5db28-89c6-58b0-9f3e-c5728dc7a67b'::uuid]),
        (2, 'Концерт', $neo2$«Концерт» написан Караваджо в 1597 году и хранится в Метрополитен-музее. Несколько юношей собрались с лютней и нотами, один смотрит прямо на вас.

Свет ложится на лица и белую рубашку, а глубина комнаты тонет. Это ещё не ночная драма поздних полотен, но приём уже тот: фигура близко, взгляд ловит зрителя, фон не рассказывает пейзаж.

Смотрите, что освещено. Ноты, рука и скула читаются, всё остальное можно не досматривать. Так Караваджо решает, куда смотреть.$neo2$, '[]'::jsonb, ARRAY['79af1e4f-dd0f-5085-8326-88583c60dd50'::uuid]),
        (3, 'Караваджо', $neo3$Микеланджело Меризи, Караваджо (1571–1610), ставит фигуру близко к краю холста и выхватывает её светом из темноты. В коллекции есть «Концерт», 1597 год, Метрополитен-музей.

Он не строит спокойную архитектуру Возрождения и не пишет тихую комнату у окна. Взгляд часто обращён к зрителю, будто сцена остановилась на секунду.

Если сомневаетесь в авторе, ищите эту вспышку на коже и почти чёрный фон. Точный придворный портрет в тёмном воздухе ближе к Веласкесу, пышная семья в полный рост — к Рубенсу.$neo3$, '[]'::jsonb, ARRAY['79af1e4f-dd0f-5085-8326-88583c60dd50'::uuid]),
        (4, 'Куда смотреть', $neo4$Сначала найдите самое светлое пятно: лицо, рука, белая ткань. Потом проверьте, куда падает тело — по диагонали или спокойной пирамидой. Затем фон: если он почти чёрный и ничего не рассказывает, это барокко этого пути.

Голландский стол, лимон и серая стена у окна — другой стиль, даже если век тот же. Пышный шёлк и несколько фигур в полный рост чаще указывают на Рубенса, сдержанный испанский портрет — на Веласкеса.$neo4$, '[]'::jsonb, ARRAY['79af1e4f-dd0f-5085-8326-88583c60dd50'::uuid, '4b823165-060b-5b73-8595-a3017cd02b32'::uuid]),
        (5, 'Жест', $neo5$Барокко держит сцену жестом. Пальцы, складка плаща или поворот плеча читаются издалека, и этот поворот чаще идёт по диагонали.

Красный и золото не лежат ровным локальным цветом, как в Возрождении: они спорят с глубокой тенью. Ткань и кожа написаны плотно, без отдельного короткого мазка импрессионистов.

Три опоры этого раздела. Свет выхватывает тело. Диагональ заменяет пирамиду. Голландский натюрморт у окна сюда не входит.$neo5$, '[]'::jsonb, ARRAY['cec5db28-89c6-58b0-9f3e-c5728dc7a67b'::uuid]),
        (6, 'Хуан де Пареха', $neo6$«Портрет Хуана де Парехи» написан Диего Веласкесом в 1650 году и хранится в Метрополитен-музее. Пареха был помощником художника; портрет сделан в Риме.

Лицо вылеплено точно, воротник и тёмный плащ держат силуэт, фон не развлекает. Света меньше, чем в «Концерте» Караваджо, но фигура всё равно выступает из глубины, а не стоит в ровной нише.

Рядом в коллекции есть семейный портрет Рубенса с Еленой Фурмен, около 1630–1640, тоже Метрополитен. Там жест шире, шёлк тяжелее, фигур несколько. У Веласкеса остаётся один человек и тёмный воздух.$neo6$, '[]'::jsonb, ARRAY['4b823165-060b-5b73-8595-a3017cd02b32'::uuid, 'cec5db28-89c6-58b0-9f3e-c5728dc7a67b'::uuid]),
        (7, 'Тест', $neo7$Один вопрос по разделу.$neo7$, $neoq$[{"prompt":"Кто написал «Концерт»?","options":[{"id":"caravaggio","label":"Караваджо"},{"id":"velazquez","label":"Диего Веласкес"},{"id":"rubens","label":"Питер Пауль Рубенс"}],"correct_option_id":"caravaggio","explanation":"«Концерт» — Караваджо, 1597 год, Метрополитен-музей."}]$neoq$::jsonb, ARRAY[]::uuid[])
) AS v(position, title_ru, body_md, questions, artwork_ids) ON TRUE
WHERE n.section_id = s.id
  AND n.position = v.position
  AND p.slug = 'neobaroque'
  AND s.position = 1;

DO $neofill$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_schema = 'public' AND table_name = 'path_nodes' AND column_name = 'summary_ru'
    ) THEN
        UPDATE path_nodes AS n
        SET
            summary_ru = v.summary_ru,
            outcomes_ru = v.outcomes_ru,
            duration_min = v.duration_min,
            tasks = v.tasks
        FROM path_sections s
        JOIN style_paths p ON p.id = s.path_id
        JOIN (
            VALUES
                (1, 'Свет выхватывает лицо из темноты, тело идёт по диагонали.', ARRAY['Барокко этого пути — XVII век, не голландская комната','Тень часто почти чёрная, жест читается издалека','Диагональ заменяет спокойную пирамиду Возрождения']::text[], 4, '[]'::jsonb),
                (2, '«Концерт», Караваджо, 1597.', ARRAY['Свет выбирает лица и белую ткань, фон можно не досматривать','Взгляд одного из юношей обращён к зрителю']::text[], 4, '[]'::jsonb),
                (3, 'Караваджо ставит фигуру близко и выхватывает её из темноты.', ARRAY['«Концерт» написан Караваджо в 1597 году','Вспышка на коже и чёрный фон отличают его от Веласкеса и Рубенса']::text[], 4, '[]'::jsonb),
                (4, 'Сначала светлое пятно, потом диагональ, потом фон.', ARRAY['Самое светлое пятно показывает, куда смотреть','Серая стена и лимон у окна — не этот стиль']::text[], 4, '[]'::jsonb),
                (5, 'Жест читается издалека и чаще идёт по диагонали.', ARRAY['Красный и золото спорят с глубокой тенью','Голландский стол у окна в этот раздел не входит']::text[], 4, '[]'::jsonb),
                (6, '«Портрет Хуана де Парехи», Веласкес, 1650.', ARRAY['Один человек в тёмном воздухе — Веласкес','Семейный портрет с Еленой Фурмен написал Рубенс']::text[], 4, '[]'::jsonb),
                (7, 'Один вопрос по всему разделу.', ARRAY['Барокко смотрит на резкий свет и жест, а не на ровный контур','«Концерт» — картина Караваджо']::text[], 3, '[{"type":"whose_brush","from":"section","count":1}]'::jsonb)
        ) AS v(position, summary_ru, outcomes_ru, duration_min, tasks) ON TRUE
        WHERE n.section_id = s.id
          AND n.position = v.position
          AND p.slug = 'neobaroque'
          AND s.position = 1;
    END IF;
END
$neofill$;

-- Renaissance, section 1. The exam stays one question so the section can be finished.

UPDATE style_paths
SET blurb_ru = 'Ясный порядок, ровный свет и фигура, которую можно обойти взглядом. Короткий путь по Возрождению.'
WHERE slug = 'renaissance';

UPDATE path_sections
SET title_ru = 'Порядок и свет'
WHERE path_id = (SELECT id FROM style_paths WHERE slug = 'renaissance')
  AND position = 1;

UPDATE path_nodes AS n
SET
    title_ru = v.title_ru,
    body_md = v.body_md,
    questions = v.questions,
    artwork_ids = v.artwork_ids
FROM path_sections s
JOIN style_paths p ON p.id = s.path_id
JOIN (
    VALUES
        (1, 'Порядок', $ren1$Возрождение в этом пути — живопись XV–XVI веков, где фигура стоит в понятном пространстве, а не выхвачена вспышкой из темноты. Свет ложится ровно, тело читается целиком, жест спокойный.

Композицию часто собирают пирамидой: голова выше, плечи и руки держат основание. Фон может быть пейзажем или нишей, но он не спорит с фигурой. Контур ясный, локальный цвет лежит плоско, без короткого отдельного мазка импрессионистов и без почти чёрного провала барокко.

Смотрите, можно ли обойти фигуру взглядом. Если да, и свет не выхватывает одно пятно из мглы, это язык этого пути.$ren1$, '[]'::jsonb, ARRAY[]::uuid[]),
        (2, 'Проверка', $ren2$Пирамида, ровный свет и ясный контур. Если тело рвётся по диагонали из почти чёрного фона, это уже другой стиль.$ren2$, '[]'::jsonb, ARRAY[]::uuid[]),
        (3, 'Мадонна с двумя ангелами', $ren3$«Мадонна с двумя ангелами» написана Сандро Боттичелли около 1485 года. Мария и младенец собраны в спокойную группу, два ангела держат её по сторонам.

Лица ясные, складки плаща читаются, пространство не тонет. Это не вспышка на щеке из темноты и не пейзаж, где фигура случайна. Группа стоит, и её можно рассмотреть целиком.

Смотрите на силуэт целиком, потом на то, как руки замыкают низ пирамиды.$ren3$, '[]'::jsonb, ARRAY['8148b4ff-fa37-5e64-aea4-ab38082ef39c'::uuid]),
        (4, 'Фрагмент', $ren4$Закройте сюжет и смотрите на кусок. У Боттичелли линия держит профиль и складку, цвет лежит ровно. Отдельный короткий мазок и синяя тень сюда не входят.$ren4$, '[]'::jsonb, ARRAY['8148b4ff-fa37-5e64-aea4-ab38082ef39c'::uuid]),
        (5, 'Боттичелли', $ren5$Сандро Боттичелли (1445–1510) рисует линию, которую видно: профиль, прядь, край плаща. В этом пути есть его «Мадонна с двумя ангелами», около 1485 года.

Он не ставит фигуру в чёрный провал и не растворяет её в свете часа. Группа спокойная, контур держит форму.

Если сомневаетесь в авторе, ищите эту линию и ясную группу, а не резкий луч на одном лице.$ren5$, '[]'::jsonb, ARRAY['8148b4ff-fa37-5e64-aea4-ab38082ef39c'::uuid]),
        (6, 'Три опоры', $ren6$Три вещи, которые здесь верны. Фигура читается целиком. Свет ровный, без вспышки из темноты. Контур держит форму, а не растворяется в мазке.$ren6$, '[]'::jsonb, ARRAY[]::uuid[]),
        (7, 'Тест', $ren7$Один вопрос по разделу.$ren7$, $renq$[{"prompt":"Кто написал «Мадонну с двумя ангелами»?","options":[{"id":"botticelli","label":"Сандро Боттичелли"},{"id":"titian","label":"Тициан"},{"id":"tintoretto","label":"Тинторетто"}],"correct_option_id":"botticelli","explanation":"Это Сандро Боттичелли, около 1485 года."}]$renq$::jsonb, ARRAY[]::uuid[])
) AS v(position, title_ru, body_md, questions, artwork_ids) ON TRUE
WHERE n.section_id = s.id
  AND n.position = v.position
  AND p.slug = 'renaissance'
  AND s.position = 1;

DO $renfill$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_schema = 'public' AND table_name = 'path_nodes' AND column_name = 'summary_ru'
    ) THEN
        UPDATE path_nodes AS n
        SET
            summary_ru = v.summary_ru,
            outcomes_ru = v.outcomes_ru,
            duration_min = v.duration_min,
            tasks = v.tasks
        FROM path_sections s
        JOIN style_paths p ON p.id = s.path_id
        JOIN (
            VALUES
                (1, 'Фигура стоит в ясном пространстве, свет ровный.', ARRAY['Возрождение этого пути читается целиком, без вспышки из темноты','Пирамида держит группу','Контур яснее отдельного мазка']::text[], 4, '[]'::jsonb),
                (2, 'Пирамида, ровный свет, ясный контур.', ARRAY['Диагональ из чёрного фона — не этот стиль']::text[], 2, '[{"type":"whose_brush","from":"source","count":1}]'::jsonb),
                (3, '«Мадонна с двумя ангелами», Боттичелли, около 1485.', ARRAY['Группа спокойная, её можно обойти взглядом','Руки замыкают низ пирамиды']::text[], 4, '[]'::jsonb),
                (4, 'Линия держит профиль и складку.', ARRAY['Фрагмент узнаётся по контуру, не по вспышке света']::text[], 2, '[{"type":"fragment","from":"source","count":1}]'::jsonb),
                (5, 'Боттичелли держит форму линией.', ARRAY['«Мадонна с двумя ангелами» — Боттичелли','Ищите ясный контур, а не луч на одном лице']::text[], 4, '[]'::jsonb),
                (6, 'Фигура целиком, ровный свет, ясный контур.', ARRAY['Свет здесь ровный','Контур держит форму']::text[], 2, '[{"type":"true_myth","from":"source","count":1}]'::jsonb),
                (7, 'Один вопрос по всему разделу.', ARRAY['Возрождение смотрит на порядок и контур','«Мадонну с двумя ангелами» написал Боттичелли']::text[], 3, '[{"type":"whose_brush","from":"section","count":1}]'::jsonb)
        ) AS v(position, summary_ru, outcomes_ru, duration_min, tasks) ON TRUE
        WHERE n.section_id = s.id
          AND n.position = v.position
          AND p.slug = 'renaissance'
          AND s.position = 1;
    END IF;
END
$renfill$;

-- Publish after the body updates: 0006 only flips rows that already exist at migration time.
DO $publish$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_schema = 'public' AND table_name = 'style_paths' AND column_name = 'published'
    ) THEN
        UPDATE style_paths AS sp
        SET published = TRUE
        WHERE sp.genre_id IS NOT NULL
          AND EXISTS (
              SELECT 1
              FROM path_nodes n
              JOIN path_sections s ON s.id = n.section_id
              WHERE s.path_id = sp.id
                AND n.body_md <> 'Материал готовится'
          );
    END IF;
END
$publish$;
