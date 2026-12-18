//! Tauri commands: thin glue between the web UI and `docdrop-core`.

use std::path::{Path, PathBuf};

use docdrop_core::{
    convert_file, has_folder_extension, write_output, BackendChoice, ConvertOptions,
};
use pulldown_cmark::{html, Event, Options, Parser};
use serde::Serialize;
use tauri::Manager;

/// What the UI needs to show for one converted file.
#[derive(Debug, Serialize)]
pub struct ConvertResponse {
    markdown: String,
    title: Option<String>,
    format: String,
    backend_used: &'static str,
    warnings: Vec<String>,
}

fn backend(name: &str) -> BackendChoice {
    match name {
        "native" => BackendChoice::Native,
        "python" => BackendChoice::Python,
        _ => BackendChoice::Auto,
    }
}

/// Run blocking work (disk, parsing) on a worker thread, never on the UI/IPC thread.
async fn off_ui<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "The task stopped unexpectedly.".to_string())
}

/// Convert one file on a worker thread so the UI never blocks.
#[tauri::command]
pub async fn convert(
    app: tauri::AppHandle,
    path: String,
    backend_name: String,
    ocr: bool,
    ocr_lang: Option<String>,
) -> Result<ConvertResponse, String> {
    let opts = ConvertOptions {
        backend: backend(&backend_name),
        ocr,
        ocr_lang,
        // Bundled models (Linux packages put resources where core doesn't look).
        ocr_models: app.path().resource_dir().ok().map(|d| d.join("models")),
        ..Default::default()
    };
    tauri::async_runtime::spawn_blocking(move || convert_file(Path::new(&path), &opts))
        .await
        .map_err(|_| "The conversion stopped unexpectedly.".to_string())?
        .map(|r| ConvertResponse {
            markdown: r.markdown,
            title: r.title,
            format: r.format.to_string(),
            backend_used: r.backend_used,
            warnings: r.warnings,
        })
        .map_err(|e| e.to_string())
}

/// Turn dropped/picked paths into a flat file list: folders are searched
/// recursively for supported files; plain files are kept as they are.
#[tauri::command]
pub async fn expand_paths(paths: Vec<String>) -> Result<Vec<String>, String> {
    off_ui(move || expand(paths)).await
}

fn expand(paths: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for p in paths.iter().map(PathBuf::from) {
        if p.is_dir() {
            out.extend(
                walkdir::WalkDir::new(&p)
                    .sort_by_file_name()
                    .into_iter()
                    .filter_map(Result::ok)
                    .filter(|e| e.file_type().is_file() && has_folder_extension(e.path()))
                    .map(|e| e.path().display().to_string()),
            );
        } else if p.is_file() {
            out.push(p.display().to_string());
        }
    }
    out
}

/// True if Microsoft's MarkItDown CLI can be found.
#[tauri::command]
pub async fn python_available() -> bool {
    tauri::async_runtime::spawn_blocking(docdrop_core::python_backend_available)
        .await
        .unwrap_or(false)
}

/// Markdown → HTML for the preview. Raw HTML from documents is shown as
/// text, never rendered, so a document can't inject markup or scripts.
#[tauri::command]
pub async fn render_markdown(markdown: String) -> Result<String, String> {
    off_ui(move || render(&markdown)).await
}

fn render(markdown: &str) -> String {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let events = Parser::new_ext(markdown, opts).map(|e| match e {
        Event::Html(t) | Event::InlineHtml(t) => Event::Text(t),
        other => other,
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

/// Save Markdown next to the source file, or into `output_dir`.
/// Returns the path written.
#[tauri::command]
pub async fn save_markdown(
    source: String,
    markdown: String,
    output_dir: Option<String>,
) -> Result<String, String> {
    off_ui(move || save(&source, &markdown, output_dir.as_deref())).await?
}

fn save(source: &str, markdown: &str, output_dir: Option<&str>) -> Result<String, String> {
    let source = Path::new(source);
    let dest = markdown_path(source, output_dir.map(Path::new))?;
    write_output(source, &dest, markdown)
        .map_err(|e| format!("Could not save {}: {e}", dest.display()))?;
    Ok(dest.display().to_string())
}

fn markdown_path(source: &Path, output_dir: Option<&Path>) -> Result<PathBuf, String> {
    let dest = match output_dir {
        Some(dir) => {
            let name = source.file_name().ok_or("The source has no file name.")?;
            dir.join(Path::new(name).with_extension("md"))
        }
        None => source.with_extension("md"),
    };
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_escapes_raw_html() {
        let html = render("# Hi\n\n<script>alert(1)</script>\n\n| a |\n|---|\n| b |\n");
        assert!(html.contains("<h1>Hi</h1>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("<table>"));
    }

    #[test]
    fn markdown_path_rules() {
        let src = Path::new("/docs/report.docx");
        assert_eq!(
            markdown_path(src, None).unwrap(),
            Path::new("/docs/report.md")
        );
        assert_eq!(
            markdown_path(src, Some(Path::new("/out"))).unwrap(),
            Path::new("/out/report.md")
        );
    }

    #[test]
    fn save_never_overwrites_source() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.md");
        std::fs::write(&src, "keep").unwrap();
        let src_s = src.display().to_string();
        assert!(save(&src_s, "new", None).is_err());
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "keep");
        let out = dir.path().join("out").display().to_string();
        let saved = save(&src_s, "new", Some(&out)).unwrap();
        assert_eq!(std::fs::read_to_string(saved).unwrap(), "new");
    }

    #[test]
    fn expand_paths_walks_folders() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        for f in ["a.docx", "sub/b.csv", "c.md", "d.mp3"] {
            std::fs::write(dir.path().join(f), "x").unwrap();
        }
        let got = expand(vec![dir.path().display().to_string()]);
        let names: Vec<_> = got
            .iter()
            .map(|p| Path::new(p).file_name().unwrap())
            .collect();
        assert_eq!(names, ["a.docx", "b.csv"]);
    }

    #[test]
    fn commands_run_off_the_calling_thread() {
        let caller = std::thread::current().id();
        let worker =
            tauri::async_runtime::block_on(off_ui(|| std::thread::current().id())).unwrap();
        assert_ne!(caller, worker);
    }

    #[test]
    fn backend_names() {
        assert_eq!(backend("native"), BackendChoice::Native);
        assert_eq!(backend("python"), BackendChoice::Python);
        assert_eq!(backend("anything"), BackendChoice::Auto);
    }
}
