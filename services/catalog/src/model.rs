#[derive(Clone, Debug)]
pub struct ArtistSeed {
    pub genre: &'static str,
    pub region: &'static str,
    pub bio_prefix: &'static str,
    pub birth: i32,
    pub death: i32,
    pub qid: Option<&'static str>,
    pub name_en: &'static str,
    pub name_ru: &'static str,
    pub queries: &'static [&'static str],
    pub must_all: &'static [&'static str],
    pub must_any: &'static [&'static str],
    pub aliases: &'static [&'static str],
    pub priority_met: bool,
    pub min_works: u8,
}

#[derive(Clone, Debug)]
pub struct Artist {
    pub genre: &'static str,
    pub region: &'static str,
    pub bio_prefix: &'static str,
    pub birth: i32,
    pub death: i32,
    pub qid: Option<String>,
    pub name_en: &'static str,
    pub name_ru: String,
    pub queries: &'static [&'static str],
    pub must_all: &'static [&'static str],
    pub must_any: &'static [&'static str],
    pub aliases: &'static [&'static str],
    pub priority_met: bool,
    pub min_works: u8,
}

impl From<&ArtistSeed> for Artist {
    fn from(s: &ArtistSeed) -> Self {
        Self {
            genre: s.genre,
            region: s.region,
            bio_prefix: s.bio_prefix,
            birth: s.birth,
            death: s.death,
            qid: s.qid.map(|q| q.to_string()),
            name_en: s.name_en,
            name_ru: s.name_ru.to_string(),
            queries: s.queries,
            must_all: s.must_all,
            must_any: s.must_any,
            aliases: s.aliases,
            priority_met: s.priority_met,
            min_works: s.min_works,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ImageSource {
    Met { primary: String, small: String },
    Aic {
        iiif_base: String,
        image_id: String,
        master_w: u32,
        master_h: u32,
    },
    Direct { url: String, width: u32, height: u32 },
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub museum: String,
    pub object_id: String,
    pub title_en: String,
    pub title_original: Option<String>,
    pub extra_titles: Vec<String>,
    pub artist_index: usize,
    pub year_start: Option<i32>,
    pub year_end: Option<i32>,
    pub circa: bool,
    pub medium_en: String,
    pub dimensions: String,
    pub license: String,
    pub source_url: String,
    pub highlight: bool,
    pub artwork_qid: Option<String>,
    pub subject_hints: Vec<String>,
    pub image: ImageSource,
}

#[derive(Clone, Debug)]
pub struct SavedImage {
    pub role: String,
    pub rel_path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug)]
pub struct Artwork {
    pub candidate: Candidate,
    pub id: String,
    pub artist_id: String,
    pub title_ru: String,
    pub medium_ru: String,
    pub description_ru: String,
    pub fame_score: i32,
    pub rarity: String,
    pub images: Vec<SavedImage>,
    pub tag_slugs: Vec<String>,
    pub aliases: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct SourceReport {
    pub slug: String,
    pub ok: u32,
    pub err: u32,
    pub candidates: u32,
    pub notes: Vec<String>,
}

impl SourceReport {
    pub fn new(slug: &str) -> Self {
        Self {
            slug: slug.to_string(),
            ..Self::default()
        }
    }

    pub fn fatal_message(&self) -> Option<String> {
        if self.ok == 0 && self.err > 0 {
            let detail = self.notes.first().map(|s| s.as_str()).unwrap_or("");
            Some(format!(
                "{}: all {} requests failed. {detail}",
                self.slug, self.err
            ))
        } else {
            None
        }
    }
}
