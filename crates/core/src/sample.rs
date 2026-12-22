//! A short original story that shows every screen with content.

use crate::book::{Book, Entity, Event, Info};
use crate::{document, import, Result};
use std::path::Path;

pub fn create(path: &Path, turkish: bool) -> Result<Book> {
    let t = |tr: &str, en: &str| (if turkish { tr } else { en }).to_string();
    let book = Book::create(
        path,
        &Info {
            title: t("Deniz Feneri Defteri (örnek)", "The Lighthouse Ledger (sample)"),
            author: String::new(),
            language: if turkish { "tr" } else { "en" }.into(),
            book_goal: 60_000,
            daily_goal: 400,
            notes: t("Fenerin ışığı kırk yıldır hiç sönmedi. Kuralı bu: sönerse biri gelir.", "The light has not gone out in forty years. That is the rule: if it does, someone comes."),
        },
    )?;
    let about = [
        (t("Ada'ya varış. Defterdeki eksik sayfa.", "Arrival on the island. A page is missing from the ledger."), "final"),
        (t("Kırk yıl önce: fenerin söndüğü gece.", "Forty years ago: the night the light went out."), "revision"),
        (t("Elif defteri tamamlar.", "Mara completes the ledger."), "draft"),
    ];
    let source = if turkish { include_str!("sample.tr.md") } else { include_str!("sample.en.md") };
    let mut chapters = vec![];
    for (c, (synopsis, status)) in import::markdown(source, "-").into_iter().zip(about) {
        let id = book.add_chapter(&c.title, Some(&document::write(&c.blocks)), None)?;
        book.set_chapter(id, &c.title, &synopsis, status)?;
        chapters.push(id);
    }

    let entity = |kind: &str, name: String, aliases: Vec<String>, summary: String, fields: Vec<(String, String)>| {
        book.save_entity(&Entity { id: None, kind: kind.into(), name, aliases, summary, fields, notes: String::new() })
    };
    let age = t("Yaş", "Age");
    let keeper = entity("character", t("Elif", "Mara"), vec![], t("Fenere yeni atanan bekçi.", "The newly appointed keeper."), vec![(age.clone(), "31".into()), (t("İstediği", "Wants"), t("Sessizlik", "Silence"))])?;
    let old = entity("character", t("Rauf", "Osric"), vec![], t("Önceki bekçi. Defteri kırk yıl tuttu.", "The former keeper. Kept the ledger for forty years."), vec![(age, "74".into()), (t("Sakladığı", "Hides"), t("Yırtık sayfa", "The torn page"))])?;
    entity("place", t("Kör Ada", "Blind Island"), vec![], t("Haritada adı var, yeri tartışmalı.", "Named on the chart, its position is disputed."), vec![])?;
    entity("item", t("Defter", "The ledger"), vec![], t("Her gece tek satır.", "One line for every night."), vec![])?;

    let event = |title: String, moment: String, chapter: usize, entities: Vec<i64>| {
        book.save_event(&Event { id: None, title, moment, description: String::new(), chapter: Some(chapters[chapter]), entities })
    };
    event(t("Fener bir geceliğine söner", "The light goes out for one night"), t("Kırk yıl önce, kasım", "Forty years ago, November"), 1, vec![old])?;
    event(t("Rauf sayfayı yırtar", "Osric tears out the page"), t("Ertesi sabah", "The next morning"), 1, vec![old])?;
    event(t("Elif adaya gelir", "Mara reaches the island"), t("Bugün, 1. gün", "Now, day 1"), 0, vec![keeper, old])?;
    event(t("Defter tamamlanır", "The ledger is completed"), t("Bugün, 9. gün", "Now, day 9"), 2, vec![keeper])?;
    Ok(book)
}
