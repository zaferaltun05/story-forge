//! A book is one SQLite file. Every change is a transaction, so a power cut never leaves half a chapter.

use crate::{document, fail, text, Result};
use chrono::{Duration, Local, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "storyforge";
const FORMAT: i64 = 1;
const APPLICATION_ID: i64 = 0x5354_4647; // "STFG"
const BACKUPS: usize = 10;
/// A new version is kept when the last one is at least this old, or before a large part of a chapter disappears.
const VERSION_MINUTES: i64 = 10;
const VERSIONS_PER_CHAPTER: i64 = 200;

pub struct Book {
    db: Connection,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Info {
    pub title: String,
    pub author: String,
    /// "tr" or "en": search rules, export metadata and quotes follow the book, not the interface.
    pub language: String,
    pub book_goal: u32,
    pub daily_goal: u32,
    pub notes: String,
}
impl Default for Info {
    fn default() -> Self {
        Info { title: String::new(), author: String::new(), language: "en".into(), book_goal: 80_000, daily_goal: 500, notes: String::new() }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterInfo { pub id: i64, pub title: String, pub synopsis: String, pub status: String, pub words: u32 }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter { #[serde(flatten)] pub info: ChapterInfo, pub doc: String }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version { pub id: i64, pub created: String, pub words: u32, pub reason: String }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entity {
    pub id: Option<i64>,
    /// character, place, item or note
    pub kind: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub summary: String,
    pub fields: Vec<(String, String)>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: Option<i64>,
    pub title: String,
    pub moment: String,
    pub description: String,
    pub chapter: Option<i64>,
    pub entities: Vec<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
/// `range` is the place in the plain text in UTF-16 units, as the editor counts.
pub struct Hit { pub chapter: i64, pub title: String, pub index: usize, pub range: (usize, usize), pub before: String, pub hit: String, pub after: String }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mention { pub chapter: i64, pub title: String, pub count: u32 }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress { pub total: u32, pub today: i64, pub streak: u32, pub days: Vec<(String, i64)> }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved { pub words: u32, pub progress: Progress }

pub const STATUSES: [&str; 4] = ["idea", "draft", "revision", "final"];
pub const KINDS: [&str; 4] = ["character", "place", "item", "note"];

impl Book {
    pub fn create(path: &Path, info: &Info) -> Result<Book> {
        if path.exists() {
            return fail("fileExists", path.display());
        }
        let book = Book::connect(path, true)?;
        book.db.execute_batch(&format!(
            "BEGIN;
            CREATE TABLE info(json TEXT NOT NULL);
            CREATE TABLE chapters(id INTEGER PRIMARY KEY AUTOINCREMENT, position INTEGER NOT NULL, title TEXT NOT NULL, synopsis TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'draft', doc TEXT NOT NULL, plain TEXT NOT NULL DEFAULT '', words INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE versions(id INTEGER PRIMARY KEY AUTOINCREMENT, chapter INTEGER NOT NULL REFERENCES chapters(id) ON DELETE CASCADE, created TEXT NOT NULL, words INTEGER NOT NULL, reason TEXT NOT NULL, doc TEXT NOT NULL);
            CREATE INDEX versions_chapter ON versions(chapter, id);
            CREATE TABLE trash(id INTEGER PRIMARY KEY, deleted TEXT NOT NULL, title TEXT NOT NULL, synopsis TEXT NOT NULL, status TEXT NOT NULL, doc TEXT NOT NULL);
            CREATE TABLE entities(id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, name TEXT NOT NULL, json TEXT NOT NULL);
            CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, position INTEGER NOT NULL, title TEXT NOT NULL, moment TEXT NOT NULL, description TEXT NOT NULL, chapter INTEGER REFERENCES chapters(id) ON DELETE SET NULL);
            CREATE TABLE event_entities(event INTEGER NOT NULL REFERENCES events(id) ON DELETE CASCADE, entity INTEGER NOT NULL REFERENCES entities(id) ON DELETE CASCADE, PRIMARY KEY(event, entity)) WITHOUT ROWID;
            CREATE TABLE daily(day TEXT PRIMARY KEY, words INTEGER NOT NULL) WITHOUT ROWID;
            PRAGMA application_id={APPLICATION_ID};
            PRAGMA user_version={FORMAT};
            COMMIT;"
        ))?;
        book.db.execute("INSERT INTO info VALUES(?1)", [to_json(info)])?;
        Ok(book)
    }

    pub fn open(path: &Path) -> Result<Book> {
        if !path.is_file() {
            return fail("fileMissing", path.display());
        }
        let book = Book::connect(path, false)?;
        let number = |sql: &str| book.db.query_row(sql, [], |r| r.get::<_, i64>(0));
        if number("PRAGMA application_id")? != APPLICATION_ID {
            return fail("notABook", path.display());
        }
        if number("PRAGMA user_version")? > FORMAT {
            return fail("newerFormat", path.display());
        }
        if book.db.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? != "ok" {
            return fail("bookDamaged", path.display());
        }
        Ok(book)
    }

    fn connect(path: &Path, create: bool) -> Result<Book> {
        use rusqlite::OpenFlags as F;
        let flags = F::SQLITE_OPEN_READ_WRITE | F::SQLITE_OPEN_NO_MUTEX | if create { F::SQLITE_OPEN_CREATE } else { F::empty() };
        let db = Connection::open_with_flags(path, flags)?;
        db.busy_timeout(std::time::Duration::from_millis(300))?;
        // Exclusive: a second window cannot open the same book and overwrite newer text.
        db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; BEGIN EXCLUSIVE; COMMIT;")?;
        Ok(Book { db, path: path.to_path_buf() })
    }

    /// Copies the open book next to it in "<name> backups" and keeps the newest ones.
    pub fn backup(&self) -> Result<PathBuf> {
        let stem = self.path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let dir = self.path.with_file_name(format!("{stem} backups"));
        std::fs::create_dir_all(&dir)?;
        let file = dir.join(format!("{stem} {}.{EXTENSION}", Local::now().format("%Y-%m-%d %H-%M-%S")));
        if !file.exists() {
            self.db.execute("VACUUM INTO ?1", [file.to_string_lossy()])?;
        }
        // Only files with our exact name pattern are removed; anything else in the folder belongs to the user.
        let mut own: Vec<PathBuf> = std::fs::read_dir(&dir)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| is_backup(p, &stem)).collect();
        own.sort();
        for old in own.iter().take(own.len().saturating_sub(BACKUPS)) {
            std::fs::remove_file(old)?;
        }
        Ok(file)
    }

    // ---- book -------------------------------------------------------------------------------------

    pub fn info(&self) -> Result<Info> {
        let json: String = self.db.query_row("SELECT json FROM info", [], |r| r.get(0))?;
        serde_json::from_str(&json).or_else(|e| fail("bookDamaged", e))
    }
    pub fn set_info(&self, info: &Info) -> Result<()> {
        if info.title.trim().is_empty() || info.title.chars().count() > 300 || !matches!(info.language.as_str(), "tr" | "en") {
            return fail("invalid", "title");
        }
        self.db.execute("UPDATE info SET json=?1", [to_json(info)])?;
        Ok(())
    }
    fn turkish(&self) -> Result<bool> {
        Ok(self.info()?.language == "tr")
    }

    // ---- chapters ---------------------------------------------------------------------------------

    pub fn chapters(&self) -> Result<Vec<ChapterInfo>> {
        self.list("SELECT id,title,synopsis,status,words FROM chapters ORDER BY position", [], chapter_info)
    }
    pub fn chapter(&self, id: i64) -> Result<Chapter> {
        self.db
            .query_row("SELECT id,title,synopsis,status,words,doc FROM chapters WHERE id=?1", [id], |r| Ok(Chapter { info: chapter_info(r)?, doc: r.get(5)? }))
            .optional()?
            .map_or_else(|| fail("notFound", id), Ok)
    }
    pub fn add_chapter(&self, title: &str, doc: Option<&str>, after: Option<i64>) -> Result<i64> {
        let empty = document::empty();
        let doc = doc.unwrap_or(&empty);
        let plain = document::plain(&document::parse(doc)?);
        let tx = self.db.unchecked_transaction()?;
        let at: i64 = match after {
            Some(id) => tx.query_row("SELECT position+1 FROM chapters WHERE id=?1", [id], |r| r.get(0))?,
            None => tx.query_row("SELECT COALESCE(MAX(position),0)+1 FROM chapters", [], |r| r.get(0))?,
        };
        tx.execute("UPDATE chapters SET position=position+1 WHERE position>=?1", [at])?;
        tx.execute("INSERT INTO chapters(position,title,doc,plain,words) VALUES(?1,?2,?3,?4,?5)", params![at, title, doc, plain, text::words(&plain)])?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }
    pub fn set_chapter(&self, id: i64, title: &str, synopsis: &str, status: &str) -> Result<()> {
        if !STATUSES.contains(&status) || title.chars().count() > 300 {
            return fail("invalid", status);
        }
        self.one(self.db.execute("UPDATE chapters SET title=?2, synopsis=?3, status=?4 WHERE id=?1", params![id, title, synopsis, status])?, id)
    }
    /// `ids` must be exactly the chapters of the book in their new order.
    pub fn order_chapters(&self, ids: &[i64]) -> Result<()> {
        self.reorder("chapters", ids)
    }
    /// The chapter goes to the trash of the book and can be brought back.
    pub fn delete_chapter(&self, id: i64) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        let n = tx.execute("INSERT INTO trash SELECT id,?2,title,synopsis,status,doc FROM chapters WHERE id=?1", params![id, now()])?;
        tx.execute("DELETE FROM chapters WHERE id=?1", [id])?;
        self.one(n, id)?;
        Ok(tx.commit()?)
    }
    pub fn trash(&self) -> Result<Vec<(i64, String, String)>> {
        self.list("SELECT id,title,deleted FROM trash ORDER BY deleted DESC", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    }
    pub fn restore_chapter(&self, id: i64) -> Result<i64> {
        let (title, synopsis, status, doc): (String, String, String, String) =
            self.db.query_row("SELECT title,synopsis,status,doc FROM trash WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        let new = self.add_chapter(&title, Some(&doc), None)?;
        self.set_chapter(new, &title, &synopsis, &status)?;
        self.db.execute("DELETE FROM trash WHERE id=?1", [id])?;
        Ok(new)
    }

    pub fn save_text(&self, id: i64, doc: &str) -> Result<Saved> {
        self.store_text(id, doc, None)?;
        Ok(Saved { words: self.chapter_words(id)?, progress: self.progress()? })
    }
    fn chapter_words(&self, id: i64) -> Result<u32> {
        Ok(self.db.query_row("SELECT words FROM chapters WHERE id=?1", [id], |r| r.get(0))?)
    }
    fn store_text(&self, id: i64, doc: &str, reason: Option<&str>) -> Result<()> {
        let plain = document::plain(&document::parse(doc)?);
        let words = text::words(&plain);
        let old = self.chapter(id)?;
        if old.doc == doc {
            return Ok(());
        }
        let last: Option<(String, String)> = self.db.query_row("SELECT created,doc FROM versions WHERE chapter=?1 ORDER BY id DESC LIMIT 1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let tx = self.db.unchecked_transaction()?;
        let stale = last.as_ref().is_none_or(|(at, _)| chrono::DateTime::parse_from_rfc3339(at).map_or(true, |t| Utc::now().signed_duration_since(t) >= Duration::minutes(VERSION_MINUTES)));
        let shrinks = old.info.words >= 50 && words < old.info.words * 7 / 10;
        if old.info.words > 0 && (reason.is_some() || stale || shrinks) && last.as_ref().is_none_or(|(_, d)| *d != old.doc) {
            let why = reason.unwrap_or(if shrinks { "shrink" } else { "auto" });
            tx.execute("INSERT INTO versions(chapter,created,words,reason,doc) VALUES(?1,?2,?3,?4,?5)", params![id, now(), old.info.words, why, old.doc])?;
            tx.execute("DELETE FROM versions WHERE chapter=?1 AND id NOT IN (SELECT id FROM versions WHERE chapter=?1 ORDER BY id DESC LIMIT ?2)", params![id, VERSIONS_PER_CHAPTER])?;
        }
        tx.execute("UPDATE chapters SET doc=?2, plain=?3, words=?4 WHERE id=?1", params![id, doc, plain, words])?;
        // The day counts what the text gained or lost. A restore counts too, or text that was deleted by mistake would stay missing from the day.
        tx.execute("INSERT INTO daily VALUES(?1,?2) ON CONFLICT(day) DO UPDATE SET words=words+?2", params![today().to_string(), i64::from(words) - i64::from(old.info.words)])?;
        Ok(tx.commit()?)
    }

    pub fn versions(&self, chapter: i64) -> Result<Vec<Version>> {
        self.list("SELECT id,created,words,reason FROM versions WHERE chapter=?1 ORDER BY id DESC", [chapter], |r| Ok(Version { id: r.get(0)?, created: r.get(1)?, words: r.get(2)?, reason: r.get(3)? }))
    }
    pub fn version_doc(&self, id: i64) -> Result<String> {
        Ok(self.db.query_row("SELECT doc FROM versions WHERE id=?1", [id], |r| r.get(0))?)
    }
    /// The present text becomes a version first, so restoring can be undone.
    pub fn restore_version(&self, id: i64) -> Result<Chapter> {
        let (chapter, doc): (i64, String) = self.db.query_row("SELECT chapter,doc FROM versions WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        self.store_text(chapter, &doc, Some("restore"))?;
        self.chapter(chapter)
    }

    // ---- characters, places, notes ----------------------------------------------------------------

    pub fn entities(&self) -> Result<Vec<Entity>> {
        let rows: Vec<(i64, String)> = self.list("SELECT id,json FROM entities ORDER BY id", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.into_iter().map(|(id, json)| serde_json::from_str(&json).map(|e| Entity { id: Some(id), ..e }).or_else(|e| fail("bookDamaged", e))).collect()
    }
    pub fn save_entity(&self, entity: &Entity) -> Result<i64> {
        if entity.name.trim().is_empty() || entity.name.chars().count() > 200 || !KINDS.contains(&entity.kind.as_str()) {
            return fail("nameNeeded", "");
        }
        let json = to_json(entity);
        match entity.id {
            Some(id) => self.one(self.db.execute("UPDATE entities SET kind=?2,name=?3,json=?4 WHERE id=?1", params![id, entity.kind, entity.name, json])?, id).map(|_| id),
            None => {
                self.db.execute("INSERT INTO entities(kind,name,json) VALUES(?1,?2,?3)", params![entity.kind, entity.name, json])?;
                Ok(self.db.last_insert_rowid())
            }
        }
    }
    pub fn delete_entity(&self, id: i64) -> Result<()> {
        self.one(self.db.execute("DELETE FROM entities WHERE id=?1", [id])?, id)
    }
    /// Chapters in which the name or an alias occurs.
    pub fn mentions(&self, id: i64) -> Result<Vec<Mention>> {
        let Some(entity) = self.entities()?.into_iter().find(|e| e.id == Some(id)) else { return fail("notFound", id) };
        let mut names = entity.aliases;
        names.push(entity.name);
        names.sort();
        names.dedup();
        let chapters: Vec<(i64, String, String)> = self.list("SELECT id,title,plain FROM chapters ORDER BY position", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(chapters.into_iter().map(|(chapter, title, plain)| Mention { chapter, title, count: names.iter().map(|n| text::mentions(&plain, n)).sum() }).filter(|m| m.count > 0).collect())
    }

    /// Characters, places and items whose names occur in one chapter.
    pub fn present(&self, chapter: i64) -> Result<Vec<i64>> {
        let plain: String = self.db.query_row("SELECT plain FROM chapters WHERE id=?1", [chapter], |r| r.get(0))?;
        Ok(self.entities()?.into_iter().filter(|e| e.kind != "note" && e.aliases.iter().chain([&e.name]).any(|n| text::mentions(&plain, n) > 0)).filter_map(|e| e.id).collect())
    }

    // ---- timeline ---------------------------------------------------------------------------------

    pub fn events(&self) -> Result<Vec<Event>> {
        let mut events = self.list("SELECT id,title,moment,description,chapter FROM events ORDER BY position", [], |r| {
            Ok(Event { id: r.get(0)?, title: r.get(1)?, moment: r.get(2)?, description: r.get(3)?, chapter: r.get(4)?, entities: vec![] })
        })?;
        for e in &mut events {
            e.entities = self.list("SELECT entity FROM event_entities WHERE event=?1 ORDER BY entity", [e.id], |r| r.get(0))?;
        }
        Ok(events)
    }
    pub fn save_event(&self, event: &Event) -> Result<i64> {
        if event.title.trim().is_empty() || event.title.chars().count() > 300 {
            return fail("nameNeeded", "");
        }
        let tx = self.db.unchecked_transaction()?;
        let id = match event.id {
            Some(id) => {
                self.one(tx.execute("UPDATE events SET title=?2,moment=?3,description=?4,chapter=?5 WHERE id=?1", params![id, event.title, event.moment, event.description, event.chapter])?, id)?;
                id
            }
            None => {
                tx.execute("INSERT INTO events(position,title,moment,description,chapter) VALUES((SELECT COALESCE(MAX(position),0)+1 FROM events),?1,?2,?3,?4)", params![event.title, event.moment, event.description, event.chapter])?;
                tx.last_insert_rowid()
            }
        };
        tx.execute("DELETE FROM event_entities WHERE event=?1", [id])?;
        for entity in &event.entities {
            tx.execute("INSERT OR IGNORE INTO event_entities VALUES(?1,?2)", [id, *entity])?;
        }
        tx.commit()?;
        Ok(id)
    }
    pub fn delete_event(&self, id: i64) -> Result<()> {
        self.one(self.db.execute("DELETE FROM events WHERE id=?1", [id])?, id)
    }
    pub fn order_events(&self, ids: &[i64]) -> Result<()> {
        self.reorder("events", ids)
    }

    // ---- search and progress ----------------------------------------------------------------------

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Hit>> {
        let turkish = self.turkish()?;
        let len = query.chars().count();
        let mut hits = Vec::new();
        let chapters: Vec<(i64, String, String)> = self.list("SELECT id,title,plain FROM chapters ORDER BY position", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        for (chapter, title, plain) in chapters {
            for (index, at) in text::find_all(&plain, query, turkish).into_iter().enumerate() {
                if hits.len() == limit {
                    return Ok(hits);
                }
                let (before, hit, after) = text::excerpt(&plain, at, len);
                let start: usize = plain.chars().take(at).map(char::len_utf16).sum();
                let range = (start, start + hit.encode_utf16().count());
                hits.push(Hit { chapter, title: title.clone(), index, range, before, hit, after });
            }
        }
        Ok(hits)
    }

    pub fn progress(&self) -> Result<Progress> {
        let total = self.db.query_row("SELECT COALESCE(SUM(words),0) FROM chapters", [], |r| r.get(0))?;
        let days: Vec<(String, i64)> = self.list("SELECT day,words FROM daily WHERE day>=?1 ORDER BY day", [(today() - Duration::days(400)).to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let goal = i64::from(self.info()?.daily_goal.max(1));
        let written = |d: NaiveDate| days.iter().find(|x| x.0 == d.to_string()).map_or(0, |x| x.1);
        // Today does not break a streak before it is over.
        let mut day = if written(today()) >= goal { today() } else { today() - Duration::days(1) };
        let mut streak = 0;
        while written(day) >= goal {
            streak += 1;
            day -= Duration::days(1);
        }
        Ok(Progress { total, today: written(today()), streak, days })
    }

    // ---- helpers ----------------------------------------------------------------------------------

    fn list<T, P: rusqlite::Params>(&self, sql: &str, p: P, map: impl FnMut(&Row<'_>) -> rusqlite::Result<T>) -> Result<Vec<T>> {
        let mut statement = self.db.prepare_cached(sql)?;
        let rows = statement.query_map(p, map)?.collect::<rusqlite::Result<Vec<T>>>()?;
        Ok(rows)
    }
    fn one(&self, changed: usize, id: i64) -> Result<()> {
        if changed == 1 { Ok(()) } else { fail("notFound", id) }
    }
    fn reorder(&self, table: &str, ids: &[i64]) -> Result<()> {
        let mut now: Vec<i64> = self.list(&format!("SELECT id FROM {table}"), [], |r| r.get(0))?;
        let mut wanted = ids.to_vec();
        now.sort_unstable();
        wanted.sort_unstable();
        if now != wanted {
            return fail("invalid", "order");
        }
        let tx = self.db.unchecked_transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(&format!("UPDATE {table} SET position=?2 WHERE id=?1"), params![id, i as i64 + 1])?;
        }
        Ok(tx.commit()?)
    }
    #[cfg(test)]
    fn set_day(&self, days_ago: i64, words: i64) {
        self.db.execute("INSERT OR REPLACE INTO daily VALUES(?1,?2)", params![(today() - Duration::days(days_ago)).to_string(), words]).unwrap();
    }
}

fn chapter_info(r: &Row<'_>) -> rusqlite::Result<ChapterInfo> {
    Ok(ChapterInfo { id: r.get(0)?, title: r.get(1)?, synopsis: r.get(2)?, status: r.get(3)?, words: r.get(4)? })
}
fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("plain data")
}
fn now() -> String {
    Utc::now().to_rfc3339()
}
fn today() -> NaiveDate {
    Local::now().date_naive()
}
fn is_backup(path: &Path, stem: &str) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    let Some(date) = name.strip_prefix(stem).and_then(|n| n.strip_prefix(' ')).and_then(|n| n.strip_suffix(&format!(".{EXTENSION}"))) else { return false };
    chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%d %H-%M-%S").is_ok()
}

#[cfg(test)]
mod tests;
