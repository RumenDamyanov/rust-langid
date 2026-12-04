use std::collections::HashMap;
use std::sync::LazyLock;

const PROFILES: &str = include_str!("../data/profiles.txt");
const CASEFOLD: &str = include_str!("../data/casefold.tsv");

pub(crate) struct Profile {
    pub code: String,
    pub name: String,
    pub script: String,
    pub ranks: HashMap<String, u32>,
}

pub(crate) struct Model {
    pub casefold: HashMap<u32, u32>,
    pub profiles: Vec<Profile>,
}

static MODEL: LazyLock<Model> = LazyLock::new(Model::load);

pub(crate) fn model() -> &'static Model {
    &MODEL
}

impl Model {
    fn load() -> Self {
        let mut casefold = HashMap::new();
        for line in CASEFOLD.lines() {
            if line.is_empty() {
                continue;
            }
            let (from, to) = line.split_once('\t').expect("casefold row");
            let from = u32::from_str_radix(from, 16).expect("casefold source");
            let to = u32::from_str_radix(to, 16).expect("casefold target");
            casefold.insert(from, to);
        }

        let mut profiles = Vec::new();
        for line in PROFILES.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('|');
            let code = parts.next().expect("language code").to_owned();
            let name = parts.next().expect("language name").to_owned();
            let script = parts.next().expect("script").to_owned();
            let mut ranks = HashMap::new();
            for (index, trigram) in parts.enumerate() {
                ranks.insert(trigram.to_owned(), index as u32);
            }
            profiles.push(Profile {
                code,
                name,
                script,
                ranks,
            });
        }

        Self { casefold, profiles }
    }
}
