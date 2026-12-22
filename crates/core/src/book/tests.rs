use super::*;
use crate::{export, sample};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Temp {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("storyforge-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn info() -> Info {
    Info { title: "Kitap".into(), language: "tr".into(), ..Default::default() }
}
fn doc(text: &str) -> String {
    document::write(&[document::Block::Paragraph(vec![document::Run { text: text.into(), ..Default::default() }])])
}
fn titles(b: &Book) -> Vec<String> {
    b.chapters().unwrap().into_iter().map(|c| c.title).collect()
}

#[test]
fn text_and_order_survive_a_restart() {
    let t = Temp::new();
    let path = t.file("ş ğ.storyforge");
    let b = Book::create(&path, &info()).unwrap();
    let ids: Vec<i64> = (0..60).map(|i| b.add_chapter(&format!("{i}"), None, None).unwrap()).collect();
    let mut order = ids.clone();
    order.reverse();
    b.order_chapters(&order).unwrap();
    assert_eq!(b.save_text(ids[3], &doc("İki kelime")).unwrap().words, 2);
    let middle = b.add_chapter("araya", None, Some(order[0])).unwrap();
    drop(b);
    let b = Book::open(&path).unwrap();
    assert_eq!(titles(&b)[..3], ["59", "araya", "58"]);
    assert_eq!(b.chapter(ids[3]).unwrap().doc, doc("İki kelime"));
    assert_eq!(b.order_chapters(&[middle]).unwrap_err().key, "invalid");
}

#[test]
fn a_book_opens_only_once_and_other_files_are_refused() {
    let t = Temp::new();
    let path = t.file("a.storyforge");
    let first = Book::create(&path, &info()).unwrap();
    assert_eq!(Book::open(&path).err().unwrap().key, "bookInUse");
    assert_eq!(Book::create(&path, &info()).err().unwrap().key, "fileExists");
    drop(first);
    assert!(Book::open(&path).is_ok());
    std::fs::write(t.file("text.storyforge"), "not a book at all, just some text".repeat(100)).unwrap();
    assert_eq!(Book::open(&t.file("text.storyforge")).err().unwrap().key, "bookDamaged");
    Connection::open(t.file("other.db")).unwrap().execute_batch("CREATE TABLE x(y)").unwrap();
    assert_eq!(Book::open(&t.file("other.db")).err().unwrap().key, "notABook");
    assert_eq!(Book::open(&t.file("none")).err().unwrap().key, "fileMissing");
}

#[test]
fn versions_keep_text_that_would_be_lost_and_restore_can_be_undone() {
    let t = Temp::new();
    let b = Book::create(&t.file("a.storyforge"), &info()).unwrap();
    let id = b.add_chapter("1", None, None).unwrap();
    let long = "kelime ".repeat(200);
    b.save_text(id, &doc(&long)).unwrap();
    assert!(b.versions(id).unwrap().is_empty(), "an empty chapter is not worth a version");
    b.save_text(id, &doc("az")).unwrap();
    let v = b.versions(id).unwrap();
    assert_eq!((v.len(), v[0].words, v[0].reason.as_str()), (1, 200, "shrink"));
    b.save_text(id, &doc("az daha")).unwrap();
    assert_eq!(b.versions(id).unwrap().len(), 1, "small edits within ten minutes share a version");
    assert_eq!(b.restore_version(v[0].id).unwrap().doc, doc(&long));
    let v = b.versions(id).unwrap();
    assert_eq!((v.len(), v[0].reason.as_str()), (2, "restore"));
    assert_eq!(b.version_doc(v[0].id).unwrap(), doc("az daha"));
    assert_eq!(b.progress().unwrap().today, 200, "text deleted by mistake counts again");
}

#[test]
fn deleted_chapter_comes_back_with_its_text() {
    let t = Temp::new();
    let b = Book::create(&t.file("a.storyforge"), &info()).unwrap();
    let id = b.add_chapter("Silinen", Some(&doc("metin")), None).unwrap();
    b.set_chapter(id, "Silinen", "özet", "final").unwrap();
    b.delete_chapter(id).unwrap();
    assert!(b.chapters().unwrap().is_empty());
    let back = b.restore_chapter(b.trash().unwrap()[0].0).unwrap();
    let c = b.chapter(back).unwrap();
    assert_eq!((c.info.synopsis.as_str(), c.info.status.as_str(), c.doc), ("özet", "final", doc("metin")));
    assert!(b.trash().unwrap().is_empty());
    assert_eq!(b.delete_chapter(999).unwrap_err().key, "notFound");
}

#[test]
fn unknown_content_never_replaces_a_chapter() {
    let t = Temp::new();
    let b = Book::create(&t.file("a.storyforge"), &info()).unwrap();
    let id = b.add_chapter("1", Some(&doc("metin")), None).unwrap();
    assert_eq!(b.save_text(id, r#"{"type":"doc","content":[{"type":"table"}]}"#).unwrap_err().key, "chapterInvalid");
    assert_eq!(b.chapter(id).unwrap().doc, doc("metin"));
}

#[test]
fn people_events_and_mentions_are_linked() {
    let t = Temp::new();
    let b = sample::create(&t.file("s.storyforge"), true).unwrap();
    let people = b.entities().unwrap();
    let rauf = people.iter().find(|e| e.name == "Rauf").unwrap();
    assert_eq!(b.mentions(rauf.id.unwrap()).unwrap().iter().map(|m| (m.title.as_str(), m.count)).collect::<Vec<_>>(), [("Eksik Sayfa", 1), ("Sönen Işık", 2), ("Son Satır", 1)]);
    let events = b.events().unwrap();
    assert_eq!(events.len(), 4);
    assert_eq!(events[2].entities.len(), 2);
    b.delete_entity(rauf.id.unwrap()).unwrap();
    assert_eq!(b.events().unwrap()[2].entities.len(), 1);
    b.delete_chapter(events[0].chapter.unwrap()).unwrap();
    assert_eq!(b.events().unwrap()[0].chapter, None);
    let mut order: Vec<i64> = events.iter().map(|e| e.id.unwrap()).collect();
    order.rotate_left(1);
    b.order_events(&order).unwrap();
    assert_eq!(b.events().unwrap()[3].title, events[0].title);
}

#[test]
fn both_samples_are_complete() {
    let t = Temp::new();
    for turkish in [true, false] {
        let b = sample::create(&t.file(&format!("{turkish}.storyforge")), turkish).unwrap();
        assert_eq!((b.chapters().unwrap().len(), b.entities().unwrap().len(), b.events().unwrap().len()), (3, 4, 4));
        assert!(b.chapters().unwrap().iter().all(|c| c.words > 25 && !c.synopsis.is_empty()));
    }
}

#[test]
fn search_follows_the_language_of_the_book() {
    let t = Temp::new();
    let b = Book::create(&t.file("a.storyforge"), &info()).unwrap();
    b.add_chapter("1", Some(&doc("IŞIK söndü. Işık yandı. isik")), None).unwrap();
    let hits = b.search("ışık", 100).unwrap();
    assert_eq!(hits.iter().map(|h| (h.hit.as_str(), h.index)).collect::<Vec<_>>(), [("IŞIK", 0), ("Işık", 1)]);
    assert_eq!(b.search("ışık", 1).unwrap().len(), 1);
    assert!(b.search("", 10).unwrap().is_empty());
}

#[test]
fn streak_counts_full_days_and_is_not_broken_by_today() {
    let t = Temp::new();
    let b = Book::create(&t.file("a.storyforge"), &Info { daily_goal: 100, ..info() }).unwrap();
    for (ago, words) in [(1, 100), (2, 250), (3, 99), (4, 500)] {
        b.set_day(ago, words);
    }
    assert_eq!(b.progress().unwrap().streak, 2);
    let id = b.add_chapter("1", None, None).unwrap();
    assert_eq!(b.save_text(id, &doc(&"a ".repeat(100))).unwrap().progress.streak, 3);
}

#[test]
fn backup_is_a_full_book_and_only_own_files_are_removed() {
    let t = Temp::new();
    let b = Book::create(&t.file("a.storyforge"), &info()).unwrap();
    b.add_chapter("1", Some(&doc("metin")), None).unwrap();
    let dir = t.file("a backups");
    std::fs::create_dir(&dir).unwrap();
    for i in 0..12 {
        std::fs::write(dir.join(format!("a 2020-01-01 00-00-{i:02}.storyforge")), "old").unwrap();
    }
    std::fs::write(dir.join("a favourite.storyforge"), "mine").unwrap();
    let file = b.backup().unwrap();
    assert_eq!(titles(&Book::open(&file).unwrap()), ["1"]);
    assert!(dir.join("a favourite.storyforge").exists());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), BACKUPS + 1);
}

#[test]
fn export_replaces_a_file_only_when_complete() {
    let t = Temp::new();
    let b = Book::create(&t.file("a.storyforge"), &info()).unwrap();
    let target = t.file("out.md");
    std::fs::write(&target, "old").unwrap();
    assert_eq!(export::write(&b, export::Format::Markdown, &target).unwrap_err().key, "nothingToExport");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "old");
    b.add_chapter("Bir", Some(&doc("metin")), None).unwrap();
    export::write(&b, export::Format::Markdown, &target).unwrap();
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "# Kitap\n\n## Bir\n\nmetin\n");
    assert_eq!(export::write(&b, export::Format::Text, &b.path).unwrap_err().key, "invalid");
}

#[test]
fn a_long_novel_stays_fast() {
    let t = Temp::new();
    let b = Book::create(&t.file("a.storyforge"), &info()).unwrap();
    let para = "Işık söndü ve Elif'in gölgesi duvarda kaldı. ".repeat(10);
    let chapter = document::write(&(0..72).map(|_| document::Block::Paragraph(vec![document::Run { text: para.clone(), ..Default::default() }])).collect::<Vec<_>>());
    for i in 0..40 {
        b.add_chapter(&format!("{i}"), Some(&chapter), None).unwrap();
    }
    assert!(b.progress().unwrap().total > 200_000);
    drop(b);
    let clock = std::time::Instant::now();
    let b = Book::open(&t.file("a.storyforge")).unwrap();
    let open = clock.elapsed();
    assert_eq!(b.search("olmayan", 100).unwrap().len(), 0);
    let search = clock.elapsed() - open;
    let first = b.chapters().unwrap()[0].id;
    let clock = std::time::Instant::now();
    b.save_text(first, &doc("kısa")).unwrap();
    let save = clock.elapsed();
    let clock = std::time::Instant::now();
    export::write(&b, export::Format::Epub, &t.file("a.epub")).unwrap();
    println!("open {open:?}, search {search:?}, save {save:?}, epub {:?}", clock.elapsed());
    assert!(open.as_secs() < 2 && search.as_secs() < 2 && save.as_millis() < 500 && clock.elapsed().as_secs() < 15);
}
