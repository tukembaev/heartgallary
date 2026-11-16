use std::collections::{HashMap, HashSet, VecDeque};

use serde_json::{json, Value};

use crate::model::{Artist, Artwork};
use crate::util::{add_days, word_count};

pub struct GenreDef {
    pub slug: &'static str,
    pub name_ru: &'static str,
    pub era_ru: &'static str,
    pub bonus_type: &'static str,
    pub sort_order: i32,
    pub description_ru: &'static str,
    pub visual_traits: &'static [&'static str],
}

pub fn genres() -> &'static [GenreDef] {
    &GENRES
}

const GENRES: [GenreDef; 8] = [
    GenreDef {
        slug: "renaissance",
        name_ru: "Возрождение",
        era_ru: "XV–XVI века",
        bonus_type: "precise_eye",
        sort_order: 1,
        description_ru: "Возрождение в этом каталоге — живопись XV–XVI веков, где сцену строят как ясное и измеримое пространство. Фигура стоит устойчиво, свет лепит объём мягко, без провала в чёрную дыру. Перспектива и спокойный контур здесь важнее театрального жеста. Такие картины удобно смотреть медленно: глаз проверяет, как части сходятся в одну уравновешенную сцену.",
        visual_traits: &[
            "Симметрия или ясный центр держат композицию",
            "Объём лепят мягкой светотенью, без чёрной дыры",
            "Пол и архитектура уходят в глубину по перспективе",
            "Контур фигуры спокойный и непрерывный",
            "Цвет локальный: одежда и небо не распадаются на мазки",
        ],
    },
    GenreDef {
        slug: "baroque",
        name_ru: "Барокко",
        era_ru: "XVII — начало XVIII века",
        bonus_type: "second_chance",
        sort_order: 2,
        description_ru: "Барокко здесь — итальянская, фландрская, испанская и французская живопись XVII века с крупным жестом и резким светом. Тело разворачивается по диагонали, ткань и металл выписаны плотно, а тень часто почти чёрная. Даже тихий сюжет похож на остановленный миг театра. Голландские картины того же столетия в этот набор не входят: у них отдельный жанр.",
        visual_traits: &[
            "Свет выхватывает лицо и руку из тёмного фона",
            "Диагональ задаёт движение вместо спокойной пирамиды",
            "Красный, золото и глубокая тень спорят друг с другом",
            "Жест крупный, пальцы и складки читаются издалека",
            "Фактура бархата, лат и кожи написана плотно",
        ],
    },
    GenreDef {
        slug: "dutch-golden-age",
        name_ru: "Золотой век Голландии",
        era_ru: "XVII век, Северные Нидерланды",
        bonus_type: "coin_percent",
        sort_order: 3,
        description_ru: "Золотой век Голландии — живопись Северных Нидерландов XVII века: портрет, пейзаж, натюрморт и комната, увиденные почти в упор. Свет обычно тихий, часто из окна, а палитра держится на сером, охре и коричневом. Стекло, мех или лимон выписаны так, что их хочется проверить взглядом. Это не фландрское барокко: меньше пафоса и больше наблюдения.",
        visual_traits: &[
            "Свет из окна ложится на стол, стену или лицо",
            "Палитра серая, коричневая, охристая, с одним ярким акцентом",
            "Комната или стол показаны неглубоко, почти на расстоянии руки",
            "Стекло, металл, ткань и кожура различаются по блеску",
            "Жест сдержанный, люди заняты обычным делом",
        ],
    },
    GenreDef {
        slug: "rococo",
        name_ru: "Рококо",
        era_ru: "первая половина и середина XVIII века",
        bonus_type: "precise_eye",
        sort_order: 4,
        description_ru: "Рококо — камерная живопись начала и середины XVIII века, прежде всего французская: светлые комнаты, прогулки и мифология без тяжёлого пафоса. Палитра сдвигается к розовому, голубому и кремовому, линия часто гнётся. Форматы меньше, чем у барокко, а жест лёгкий. Даже портрет здесь больше про шёлк, пудру и изгиб позы, чем про мрачную драму.",
        visual_traits: &[
            "Палитра светлая: розовый, голубой, кремовый, золотистый",
            "Линии гнутся, поза часто S-образная",
            "Формат небольшой, сцена камерная",
            "Мазок мягкий, контур не режется резкой тенью",
            "Ткань, пудра и сад важнее мрачного фона",
        ],
    },
    GenreDef {
        slug: "romanticism",
        name_ru: "Романтизм",
        era_ru: "конец XVIII — первая половина XIX века",
        bonus_type: "second_chance",
        sort_order: 5,
        description_ru: "Романтизм в наборе — живопись конца XVIII и первой половины XIX века, где природа, история или ночь передают сильное чувство. Небо часто важнее лица: буря, туман, закат, даль. Человек, если он есть, мал рядом со скалой, морем или руиной. Контраст нужен не для отчёта о дне, а для настроения.",
        visual_traits: &[
            "Небо, море или руина занимают больше места, чем фигура",
            "Свет вспыхивает на краю тучи, скалы или горизонта",
            "Контраст тёмной массы и яркого просвета",
            "Даль глубокая, передний план часто тёмный",
            "Жест взволнованный или, наоборот, одиноко застывший",
        ],
    },
    GenreDef {
        slug: "realism",
        name_ru: "Реализм",
        era_ru: "середина и вторая половина XIX века",
        bonus_type: "precise_eye",
        sort_order: 6,
        description_ru: "Реализм здесь — живопись середины и второй половины XIX века, которая смотрит на работу, лицо и пейзаж без салонной позы. Свет дневной и довольно ровный, цвет землистый, рисунок плотный. Сюжет можно пересказать как наблюдение: кто стоит, что держит, какая погода. Это не импрессионизм: мазок не разбирает предмет на цветные удары.",
        visual_traits: &[
            "Свет дневной и ровный, без театрального прожектора",
            "Цвета землистые, приглушённые, близкие к натуре",
            "Рисунок плотный: лицо, руки и одежда не распадаются",
            "Люди заняты делом или просто стоят, без аллегории",
            "Фон — конкретное место, а не условная темнота",
        ],
    },
    GenreDef {
        slug: "impressionism",
        name_ru: "Импрессионизм",
        era_ru: "1860–1880-е годы",
        bonus_type: "second_chance",
        sort_order: 7,
        description_ru: "Импрессионизм — живопись 1860–1880-х, в которой свет и час дня важнее чёткого контура. Чистые цвета кладут рядом отдельными мазками, а тень становится синей или лиловой, а не чёрной. Часто это улица, вода, сад или комната, увиденные будто мимоходом. Эдуар Мане стоит в том же наборе: он рядом с импрессионистами по времени и по сюжетам современной жизни, хотя пишет пятном плотнее.",
        visual_traits: &[
            "Отдельные мазки чистого цвета лежат рядом",
            "Тень цветная: синяя, лиловая или зелёная, не чёрная",
            "Контур мягкий или обрывается",
            "Кадр часто срезан, как случайный взгляд",
            "Мотив — воздух, вода, улица, сад, дневной досуг",
        ],
    },
    GenreDef {
        slug: "post-impressionism",
        name_ru: "Постимпрессионизм",
        era_ru: "1880–1900-е годы",
        bonus_type: "coin_percent",
        sort_order: 8,
        description_ru: "Постимпрессионизм — живопись последних десятилетий XIX века у художников, которые прошли через импрессионистический цвет, но снова собрали форму. У кого-то это ясная плоскость и контур, у кого-то точка, у кого-то толстый направленный мазок. Цвет уже не только про час дня: им передают вес предмета, жару или настроение. Картина выглядит собраннее и твёрже, чем этюд на пленэре.",
        visual_traits: &[
            "Цвет гуще и самостоятельнее, чем запись погоды",
            "Форма собрана в крупные плоскости или системы мазка",
            "Контур может быть жёстким и заметным",
            "Пространство строится из цветовых масс, не из тонкой дымки",
            "Фактура краски читается с расстояния вытянутой руки",
        ],
    },
];

pub fn genre_name(slug: &str) -> &'static str {
    GENRES
        .iter()
        .find(|g| g.slug == slug)
        .map(|g| g.name_ru)
        .unwrap_or("неизвестный стиль")
}

pub struct TrailOut {
    pub slug: String,
    pub title_ru: String,
    pub summary_ru: String,
    pub days: Vec<TrailDayOut>,
}

pub struct TrailDayOut {
    pub day_index: i32,
    pub lesson_ru: String,
    pub artwork_ids: Vec<String>,
    pub questions: Value,
}

pub fn build_trails(works: &[Artwork], artists: &[Artist]) -> Vec<TrailOut> {
    let mut trails = Vec::new();
    let impressionists = by_genre(works, artists, "impressionism");
    let spread = spread_by_artist(&impressionists);
    let days = cycle_days(&spread, 5);
    if days.len() == 5 {
        trails.push(make_trail(
            "impressionism-5",
            "Импрессионизм за 5 дней",
            "Пять коротких дней, чтобы узнать импрессионизм по свету, мазку и сюжетам современной жизни. Каждый день — три картины каталога и вопросы.",
            IMPRESSIONISM_LESSONS,
            &days,
            &spread,
            artists,
        ));
    }
    let monet_manet = monet_manet_pool(works, artists);
    let mm_days = cycle_days(&monet_manet, 5);
    if mm_days.len() == 5 {
        trails.push(make_trail(
            "monet-manet",
            "Как отличить Моне от Мане",
            "Пять дней, чтобы перестать путать Клода Моне и Эдуара Мане. Смотрим на тень, силуэт и мазок, а не на похожую фамилию.",
            MONET_MANET_LESSONS,
            &mm_days,
            &monet_manet,
            artists,
        ));
    }
    trails
}

pub fn daily_challenges(works: &[Artwork], artists: &[Artist]) -> Vec<(String, String)> {
    if works.is_empty() {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..works.len()).collect();
    order.sort_by(|&a, &b| {
        works[b]
            .fame_score
            .cmp(&works[a].fame_score)
            .then(works[a].id.cmp(&works[b].id))
    });
    let ban_n = if order.len() > 36 { 8 } else { 3.min(order.len() / 10) };
    let banned: HashSet<usize> = order.iter().take(ban_n).copied().collect();
    let n = order.len();
    let start = if n > 40 { n * 20 / 100 } else { 0 };
    let end = if n > 40 { (n * 85 / 100).max(start + 1) } else { n };
    let mut window: Vec<usize> = order[start..end]
        .iter()
        .copied()
        .filter(|i| !banned.contains(i))
        .collect();
    if window.len() < 30 {
        window = order.into_iter().filter(|i| !banned.contains(i)).collect();
    }
    let mut by_genre: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for i in window {
        let g = artists[works[i].candidate.artist_index].genre;
        by_genre.entry(g).or_default().push_back(i);
    }
    let mut picked = Vec::new();
    let mut seen = HashSet::new();
    while picked.len() < 30 {
        let mut progress = false;
        for g in crate::artists::genre_order() {
            if picked.len() >= 30 {
                break;
            }
            if let Some(q) = by_genre.get_mut(*g) {
                if let Some(i) = q.pop_front() {
                    if seen.insert(i) {
                        picked.push(i);
                        progress = true;
                    }
                }
            }
        }
        if !progress {
            break;
        }
    }
    if picked.len() < 30 {
        let mut rest: Vec<usize> = (0..works.len())
            .filter(|i| !seen.contains(i) && !banned.contains(i))
            .collect();
        rest.sort_by(|&a, &b| works[a].fame_score.cmp(&works[b].fame_score).then(works[a].id.cmp(&works[b].id)));
        for i in rest {
            if picked.len() >= 30 {
                break;
            }
            picked.push(i);
        }
    }
    picked
        .into_iter()
        .enumerate()
        .map(|(offset, i)| (add_days(2026, 11, 13, offset as i32), works[i].id.clone()))
        .collect()
}

const IMPRESSIONISM_LESSONS: [&str; 5] = [
    "Импрессионизм узнаётся по свету, а не по сюжету. Цвета кладут рядом отдельными мазками, тень пишут синим, лиловым или зелёным, а не чёрным. Край предмета мягкий: форма собирается на расстоянии. Эти три работы держат один приём — конкретный час дня важнее ровного контура.",
    "Импрессионисты писали вокзал, бульвар, кафе и лодку так же серьёзно, как раньше писали миф. Композиция часто срезана, будто взгляд задел сцену мимоходом. Чёрный контур не держит фигуры: их держит пятно света и цвет одежды. Городской мотив остаётся узнаваемым без тщательной прорисовки каждой детали.",
    "Портрет здесь редко бывает застывшим. Человек занят делом: танцем, чтением, прогулкой, разговором. Лицо может быть мягким, а платье — россыпью цветных ударов. Это не салонная точность реализма и не тяжёлый жест барокко. Поза читается общим силуэтом, а не каждой складкой.",
    "Моне и его соседи возвращались к стогу, фасаду, пруду или берегу, чтобы записать, как меняется цвет. Место почти то же, а картина другая: утро, закат или туман. Значит, тема — не предмет, а освещение. Если мотив повторяется, смотрите, какой цвет взяла тень.",
    "Реализм держит плотный рисунок и ровный дневной свет. Постимпрессионизм снова собирает форму: плоскость, точка или жёсткий контур. Импрессионизм стоит между ними. Предмет узнаваем, но граница размыта, а тень цветная. На этих трёх работах проверяйте именно тень и край, не сюжет.",
];

const MONET_MANET_LESSONS: [&str; 5] = [
    "Клода Моне и Эдуара Мане путают из-за похожих имён, но это два художника. Мане старше и дольше держит связь с мастерской: крупное пятно, твёрдый силуэт, иногда почти плоский фон. Моне последовательнее пишет на воздухе и дробит свет на цветные касания. Сравнивайте краску, а не память о фамилии.",
    "У Мане фигура часто читается как цельное пятно на простом фоне. Свет не мерцает по всей поверхности: он отделяет лицо, руку или платье от темноты. Контур решительнее, чем у Моне, и чёрный ещё не изгнан из палитры. Это ближе к старому портрету, чем к этюду неба. Ищите, где одна тёмная масса держит всю сцену.",
    "У Моне тень синяя, лиловая или зелёная, а даль написана той же дробной кистью, что трава или вода. Линия горизонта легко растворяется. Даже если на картине есть люди, главный предмет — час и воздух. Сравните воду, небо и землю: границы между ними слабее, чем у Мане.",
    "Оба писали отдых, город и воду, поэтому сюжет — плохой признак автора. Смотрите на кисть. У Мане пятно шире и форма собраннее. У Моне поверхность дробится на отдельные удары. Если убрать подпись, остаётся этот след руки. Проверьте три работы дня именно так.",
    "Сначала спросите, есть ли цвет в тени и распался ли край на мазки: так чаще выглядит Моне. Потом спросите, держится ли сцена на крупном силуэте и более ровном фоне: так чаще выглядит Мане. Оба в этом каталоге стоят в импрессионизме, потому что делят эпоху современной жизни, но рука у них разная.",
];

fn make_trail(
    slug: &str,
    title: &str,
    summary: &str,
    lessons: [&str; 5],
    days: &[Vec<Artwork>],
    pool: &[Artwork],
    artists: &[Artist],
) -> TrailOut {
    let mut out_days = Vec::new();
    for (i, day) in days.iter().enumerate() {
        let day_index = (i + 1) as i32;
        let older = matches!(day_index, 2 | 4 | 5);
        let lesson = finish_lesson(lessons[i], day, artists);
        let questions = questions_for_day(day, pool, artists, older, day_index as u64);
        out_days.push(TrailDayOut {
            day_index,
            lesson_ru: lesson,
            artwork_ids: day.iter().map(|w| w.id.clone()).collect(),
            questions,
        });
    }
    TrailOut {
        slug: slug.to_string(),
        title_ru: title.to_string(),
        summary_ru: summary.to_string(),
        days: out_days,
    }
}

fn finish_lesson(base: &str, day: &[Artwork], artists: &[Artist]) -> String {
    let authors = authors_sentence(day, artists);
    let with = if authors.is_empty() {
        base.to_string()
    } else {
        format!("{base} {authors}")
    };
    if word_count(&with) <= 120 {
        with
    } else if word_count(base) <= 120 {
        base.to_string()
    } else {
        base.split_whitespace().take(110).collect::<Vec<_>>().join(" ")
    }
}

fn authors_sentence(day: &[Artwork], artists: &[Artist]) -> String {
    let mut names = Vec::new();
    for work in day {
        let name = artists[work.candidate.artist_index].name_ru.clone();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match names.len() {
        0 => String::new(),
        1 => format!("Автор дня: {}.", names[0]),
        _ => {
            let last = names.last().cloned().unwrap_or_default();
            let head = names[..names.len() - 1].join(", ");
            format!("Авторы дня: {head} и {last}.")
        }
    }
}

fn questions_for_day(
    day: &[Artwork],
    pool: &[Artwork],
    artists: &[Artist],
    older: bool,
    seed: u64,
) -> Value {
    let mut qs = Vec::new();
    let styles = if older { 2 } else { 3 };
    for i in 0..styles {
        if day.is_empty() {
            break;
        }
        qs.push(style_question(&day[i % day.len()], artists, seed.wrapping_add(i as u64)));
    }
    if older {
        if let Some(q) = older_question(day, artists, seed.wrapping_add(9))
            .or_else(|| older_question(pool, artists, seed.wrapping_add(11)))
        {
            qs.push(q);
        } else if let Some(work) = day.first() {
            qs.push(style_question(work, artists, seed.wrapping_add(13)));
        }
    }
    Value::Array(qs)
}

fn style_question(work: &Artwork, artists: &[Artist], seed: u64) -> Value {
    let genre = artists[work.candidate.artist_index].genre;
    let mut raw = vec![(genre, genre_name(genre))];
    for slug in distractors(genre) {
        raw.push((slug, genre_name(slug)));
    }
    let correct_id = "o1".to_string();
    let mut options: Vec<Value> = raw
        .into_iter()
        .enumerate()
        .map(|(i, (slug, label))| {
            json!({
                "id": format!("o{}", i + 1),
                "label_ru": label,
                "genre_slug": slug,
            })
        })
        .collect();
    shuffle(&mut options, seed);
    let prompt = match seed % 3 {
        0 => "К какому стилю ближе эта картина?",
        1 => "Какой стиль вы узнаёте по этой работе?",
        _ => "К какому стилю относится эта картина?",
    };
    json!({
        "mode": "style",
        "prompt_ru": prompt,
        "artwork_id": work.id,
        "options": options,
        "correct_option_id": correct_id,
    })
}

fn older_question(works: &[Artwork], artists: &[Artist], seed: u64) -> Option<Value> {
    let (older, newer) = best_year_pair(works)?;
    let mut options = vec![
        json!({
            "id": "o1",
            "artwork_id": older.id,
            "label_ru": short_label(older, artists),
        }),
        json!({
            "id": "o2",
            "artwork_id": newer.id,
            "label_ru": short_label(newer, artists),
        }),
    ];
    shuffle(&mut options, seed);
    Some(json!({
        "mode": "older_younger",
        "prompt_ru": "Какая картина создана раньше?",
        "options": options,
        "correct_option_id": "o1",
    }))
}

fn best_year_pair(works: &[Artwork]) -> Option<(&Artwork, &Artwork)> {
    let mut best: Option<(&Artwork, &Artwork, i32)> = None;
    for i in 0..works.len() {
        for j in (i + 1)..works.len() {
            let (Some(yi), Some(yj)) = (works[i].candidate.year_start, works[j].candidate.year_start) else {
                continue;
            };
            let gap = (yi - yj).abs();
            if gap < 1 {
                continue;
            }
            if best.as_ref().map(|b| gap > b.2).unwrap_or(true) {
                let (older, newer) = if yi <= yj {
                    (&works[i], &works[j])
                } else {
                    (&works[j], &works[i])
                };
                best = Some((older, newer, gap));
            }
        }
    }
    best.map(|(a, b, _)| (a, b))
}

fn short_label(work: &Artwork, artists: &[Artist]) -> String {
    let title: String = work.title_ru.chars().take(80).collect();
    let name = &artists[work.candidate.artist_index].name_ru;
    format!("{title} — {name}")
}

fn distractors(genre: &str) -> [&'static str; 3] {
    match genre {
        "impressionism" => ["realism", "post-impressionism", "romanticism"],
        "post-impressionism" => ["impressionism", "realism", "romanticism"],
        "realism" => ["impressionism", "romanticism", "baroque"],
        "romanticism" => ["realism", "baroque", "renaissance"],
        "baroque" => ["renaissance", "dutch-golden-age", "rococo"],
        "dutch-golden-age" => ["baroque", "realism", "rococo"],
        "rococo" => ["baroque", "romanticism", "renaissance"],
        "renaissance" => ["baroque", "rococo", "dutch-golden-age"],
        _ => ["baroque", "realism", "impressionism"],
    }
}

fn shuffle(items: &mut [Value], mut seed: u64) {
    if seed == 0 {
        seed = 1;
    }
    let mut i = items.len();
    while i > 1 {
        i -= 1;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let j = (seed >> 33) as usize % (i + 1);
        items.swap(i, j);
    }
}

fn by_genre(works: &[Artwork], artists: &[Artist], genre: &str) -> Vec<Artwork> {
    works
        .iter()
        .filter(|w| artists[w.candidate.artist_index].genre == genre)
        .cloned()
        .collect()
}

fn spread_by_artist(works: &[Artwork]) -> Vec<Artwork> {
    let mut by: HashMap<usize, VecDeque<Artwork>> = HashMap::new();
    for work in works {
        by.entry(work.candidate.artist_index)
            .or_default()
            .push_back(work.clone());
    }
    let mut keys: Vec<usize> = by.keys().copied().collect();
    keys.sort_unstable();
    let mut out = Vec::new();
    loop {
        let mut progress = false;
        for key in &keys {
            if let Some(work) = by.get_mut(key).and_then(|q| q.pop_front()) {
                out.push(work);
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    out
}

fn monet_manet_pool(works: &[Artwork], artists: &[Artist]) -> Vec<Artwork> {
    let monets: Vec<Artwork> = works
        .iter()
        .filter(|w| artists[w.candidate.artist_index].name_en == "Claude Monet")
        .cloned()
        .collect();
    let manets: Vec<Artwork> = works
        .iter()
        .filter(|w| artists[w.candidate.artist_index].name_en == "Édouard Manet")
        .cloned()
        .collect();
    let mut pool = Vec::new();
    let n = monets.len().max(manets.len());
    for i in 0..n {
        if let Some(w) = monets.get(i) {
            pool.push(w.clone());
        }
        if let Some(w) = manets.get(i) {
            pool.push(w.clone());
        }
    }
    if pool.len() < 3 {
        for work in by_genre(works, artists, "impressionism") {
            if pool.iter().any(|p| p.id == work.id) {
                continue;
            }
            pool.push(work);
            if pool.len() >= 6 {
                break;
            }
        }
    }
    pool
}

fn cycle_days(pool: &[Artwork], days: usize) -> Vec<Vec<Artwork>> {
    if pool.len() < 3 {
        return Vec::new();
    }
    let mut cursor = 0usize;
    let mut out = Vec::new();
    for _ in 0..days {
        let mut day = Vec::new();
        let mut guard = 0usize;
        while day.len() < 3 && guard < pool.len() * 3 {
            let work = &pool[cursor % pool.len()];
            cursor += 1;
            guard += 1;
            if day.iter().any(|d: &Artwork| d.id == work.id) {
                continue;
            }
            day.push(work.clone());
        }
        if day.len() == 3 {
            out.push(day);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lessons_stay_under_limit_and_genres_have_five_traits() {
        for lesson in IMPRESSIONISM_LESSONS.iter().chain(MONET_MANET_LESSONS.iter()) {
            let n = word_count(lesson);
            assert!(n <= 100, "{n} words: {lesson}");
            assert!(n >= 30, "lesson too short: {lesson}");
        }
        assert_eq!(GENRES.len(), 8);
        for genre in &GENRES {
            assert_eq!(genre.visual_traits.len(), 5, "{}", genre.slug);
            let sentences = genre.description_ru.chars().filter(|c| *c == '.').count();
            assert!(
                (2..=4).contains(&sentences),
                "{} has {sentences} sentences",
                genre.slug
            );
        }
    }

    #[test]
    fn distractors_do_not_repeat_the_answer() {
        for genre in &GENRES {
            let wrong = distractors(genre.slug);
            assert!(!wrong.contains(&genre.slug));
            assert_eq!(wrong.len(), 3);
        }
    }
}
