#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Connects the page to the core library. One book is open at a time.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use storyforge_core::{book::*, export, import, sample, text, Error, Result};
use tauri::{Manager, State};

struct App {
    book: Mutex<Option<Book>>,
    settings: PathBuf,
}

impl App {
    fn with<T>(&self, f: impl FnOnce(&Book) -> Result<T>) -> Result<T> {
        let guard = self.book.lock().unwrap_or_else(|e| e.into_inner());
        f(guard.as_ref().ok_or(Error { key: "noBook", detail: String::new() })?)
    }
    /// Closes the open book first, because it holds an exclusive lock.
    fn replace(&self, open: impl FnOnce() -> Result<Book>) -> Result<Value> {
        let mut guard = self.book.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
        let book = open()?;
        // A full disk or a read-only folder must not keep the writer out of the book.
        let backup = book.backup().err();
        let answer = json!({ "path": book.path, "info": book.info()?, "backupError": backup });
        *guard = Some(book);
        Ok(answer)
    }
    fn read_settings(&self) -> Value {
        std::fs::read_to_string(&self.settings).ok().and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
    }
}

/// Declares commands that only pass their arguments to the open book.
macro_rules! book_commands {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $out:ty = |$b:ident| $body:expr;)*) => {
        $(#[tauri::command] fn $name(app: State<App>, $($arg: $ty),*) -> Result<$out> { app.with(|$b| $body) })*
    };
}
book_commands! {
    info_set(info: Info) -> () = |b| b.set_info(&info);
    chapters() -> Vec<ChapterInfo> = |b| b.chapters();
    chapter(id: i64) -> Chapter = |b| b.chapter(id);
    chapter_add(title: String, after: Option<i64>) -> i64 = |b| b.add_chapter(&title, None, after);
    chapter_set(id: i64, title: String, synopsis: String, status: String) -> () = |b| b.set_chapter(id, &title, &synopsis, &status);
    chapter_order(ids: Vec<i64>) -> () = |b| b.order_chapters(&ids);
    chapter_delete(id: i64) -> () = |b| b.delete_chapter(id);
    chapter_save(id: i64, doc: String) -> Saved = |b| b.save_text(id, &doc);
    chapter_present(id: i64) -> Vec<i64> = |b| b.present(id);
    trash() -> Vec<(i64, String, String)> = |b| b.trash();
    trash_restore(id: i64) -> i64 = |b| b.restore_chapter(id);
    versions(chapter: i64) -> Vec<Version> = |b| b.versions(chapter);
    version_doc(id: i64) -> String = |b| b.version_doc(id);
    version_restore(id: i64) -> Chapter = |b| b.restore_version(id);
    entities() -> Vec<Entity> = |b| b.entities();
    entity_save(entity: Entity) -> i64 = |b| b.save_entity(&entity);
    entity_delete(id: i64) -> () = |b| b.delete_entity(id);
    entity_mentions(id: i64) -> Vec<Mention> = |b| b.mentions(id);
    events() -> Vec<Event> = |b| b.events();
    event_save(event: Event) -> i64 = |b| b.save_event(&event);
    event_delete(id: i64) -> () = |b| b.delete_event(id);
    event_order(ids: Vec<i64>) -> () = |b| b.order_events(&ids);
    search(query: String) -> Vec<Hit> = |b| b.search(&query, 300);
    progress() -> Progress = |b| b.progress();
    book_export(format: export::Format, path: PathBuf) -> () = |b| export::write(b, format, &path);
}

#[tauri::command]
fn book_create(app: State<App>, path: PathBuf, info: Info) -> Result<Value> {
    app.replace(|| Book::create(&path, &info))
}
#[tauri::command]
fn book_open(app: State<App>, path: PathBuf) -> Result<Value> {
    app.replace(|| Book::open(&path))
}
#[tauri::command]
fn book_sample(app: State<App>, path: PathBuf, turkish: bool) -> Result<Value> {
    app.replace(|| sample::create(&path, turkish))
}
#[tauri::command]
fn book_close(app: State<App>) {
    *app.book.lock().unwrap_or_else(|e| e.into_inner()) = None;
}
/// Adds the chapters of a Markdown or text file to the open book.
#[tauri::command]
fn book_import(app: State<App>, path: PathBuf, untitled: String) -> Result<usize> {
    let bytes = read_limited(&path)?;
    let source = String::from_utf8(bytes).map_err(|_| Error { key: "notUtf8", detail: path.display().to_string() })?;
    app.with(|b| {
        let chapters = import::markdown(&source, &untitled);
        for c in &chapters {
            b.add_chapter(&c.title.chars().take(300).collect::<String>(), Some(&storyforge_core::document::write(&c.blocks)), None)?;
        }
        Ok(chapters.len())
    })
}
fn read_limited(path: &Path) -> Result<Vec<u8>> {
    let size = std::fs::metadata(path)?.len();
    if size > storyforge_core::document::MAX_BYTES as u64 {
        return storyforge_core::fail("fileTooLarge", path.display());
    }
    Ok(std::fs::read(path)?)
}
#[tauri::command]
fn count_words(text: String) -> u32 {
    text::words(&text)
}

/// Settings plus what the library shows: recent books that still exist.
#[tauri::command]
fn settings(app: State<App>) -> Value {
    let mut s = app.read_settings();
    let recent: Vec<Value> = s["recent"].as_array().cloned().unwrap_or_default().into_iter().map(|mut r| {
        r["missing"] = json!(!r["path"].as_str().is_some_and(|p| Path::new(p).is_file()));
        r
    }).collect();
    s["recent"] = json!(recent);
    s["version"] = json!(env!("CARGO_PKG_VERSION"));
    s
}
#[tauri::command]
fn settings_set(app: State<App>, key: String, value: Value) -> Result<()> {
    let mut s = app.read_settings();
    s[key.as_str()] = value;
    let part = app.settings.with_extension("part");
    std::fs::write(&part, s.to_string())?;
    Ok(std::fs::rename(part, &app.settings)?)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // STORYFORGE_DATA lets tests and portable copies keep their settings apart.
            let dir = match std::env::var_os("STORYFORGE_DATA") {
                Some(d) => PathBuf::from(d),
                None => app.path().app_config_dir()?,
            };
            std::fs::create_dir_all(&dir)?;
            app.manage(App { book: Mutex::new(None), settings: dir.join("settings.json") });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            info_set, chapters, chapter, chapter_add, chapter_set, chapter_order, chapter_delete, chapter_save, chapter_present, trash, trash_restore,
            versions, version_doc, version_restore, entities, entity_save, entity_delete, entity_mentions, events, event_save, event_delete, event_order,
            search, progress, book_export, book_create, book_open, book_sample, book_close, book_import, count_words, settings, settings_set
        ])
        .run(tauri::generate_context!())
        .expect("StoryForge could not start");
}
