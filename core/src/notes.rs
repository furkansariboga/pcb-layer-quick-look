use crate::model::Lang;

/// Things that the user should know. Each one is said once.
#[derive(Default)]
pub struct Notes {
    lang: Lang,
    texts: Vec<String>,
}
impl Notes {
    pub fn new(lang: Lang) -> Self {
        Notes { lang, texts: vec![] }
    }
    pub fn add(&mut self, english: &str, turkish: &str) {
        let text = self.lang.pick(english, turkish);
        if !self.texts.contains(&text) {
            self.texts.push(text);
        }
    }
    pub fn text(&self) -> String {
        self.texts.join(" ")
    }
}
