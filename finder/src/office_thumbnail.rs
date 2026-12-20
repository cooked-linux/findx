//! Office and text document thumbnails, converted to PDF in an isolated LibreOffice profile.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::oneshot;

use crate::pdf_thumbnail::{self, PdfThumbnailError};

/// Formats for which Finder can request a document preview.
pub fn is_office_document(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "docx"
                    | "doc"
                    | "pptx"
                    | "ppt"
                    | "xlsx"
                    | "xls"
                    | "rtf"
                    | "md"
                    | "markdown"
                    | "csv"
                    | "html"
                    | "htm"
                    | "txt"
            )
        })
}

/// Requests a preview. Dropping the receiver cancels the conversion.
pub fn request(
    path: PathBuf,
    edge: u32,
) -> Option<oneshot::Receiver<Result<Arc<Vec<u8>>, PdfThumbnailError>>> {
    pdf_thumbnail::request_kind(path, edge, true)
}

pub(crate) async fn render(path: &Path, edge: u32) -> Result<Vec<u8>, PdfThumbnailError> {
    tokio::time::timeout(Duration::from_secs(12), convert(path, edge))
        .await
        .map_err(|_| PdfThumbnailError::Timeout)?
}

async fn convert(path: &Path, edge: u32) -> Result<Vec<u8>, PdfThumbnailError> {
    if !is_office_document(path) {
        return Err(PdfThumbnailError::InvalidFile);
    }
    let absolute = tokio::fs::canonicalize(path)
        .await
        .map_err(|_| PdfThumbnailError::InvalidFile)?;
    let temp = tempfile::tempdir().map_err(|_| PdfThumbnailError::RenderFailed)?;
    let profile = temp.path().join("profile");
    let profile_uri = shared::thumbnail::canonical_file_uri(&profile)
        .map_err(|_| PdfThumbnailError::RenderFailed)?;
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let input = if matches!(extension.as_str(), "md" | "markdown" | "csv") {
        // LibreOffice imports HTML reliably. Limit text conversion to a bounded input.
        let meta = tokio::fs::metadata(&absolute)
            .await
            .map_err(|_| PdfThumbnailError::InvalidFile)?;
        if meta.len() > 2 * 1024 * 1024 {
            return Err(PdfThumbnailError::InvalidFile);
        }
        let text = tokio::fs::read_to_string(&absolute)
            .await
            .map_err(|_| PdfThumbnailError::InvalidFile)?;
        let input = temp.path().join("preview.html");
        let html = if extension == "csv" {
            csv_html(&text)
        } else {
            markdown_html(&text)
        };
        tokio::fs::write(&input, html)
            .await
            .map_err(|_| PdfThumbnailError::RenderFailed)?;
        input
    } else {
        absolute
    };
    let mut stem = input
        .file_stem()
        .ok_or(PdfThumbnailError::InvalidFile)?
        .to_os_string();
    stem.push(".pdf");
    let output = temp.path().join(stem);
    let mut command = tokio::process::Command::new("soffice");
    command
        .kill_on_drop(true)
        .arg(format!("-env:UserInstallation={profile_uri}"))
        .args(["--headless", "--nologo", "--nodefault", "--norestore"]);
    let status = command
        .args(["--convert-to", "pdf", "--outdir"])
        .arg(temp.path())
        .arg(&input)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
        .map_err(|_| PdfThumbnailError::RendererUnavailable)?;
    if !status.success() || !tokio::fs::try_exists(&output).await.unwrap_or(false) {
        return Err(PdfThumbnailError::RenderFailed);
    }
    pdf_thumbnail::render(&output, edge).await
}

fn markdown_html(text: &str) -> String {
    let mut html = String::from("<!doctype html><html><head><meta charset=\"utf-8\"></head><body>");
    let mut code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            html.push_str(if code { "</pre>" } else { "<pre>" });
            code = !code;
            continue;
        }
        let escaped = line
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        if code {
            html.push_str(&escaped);
            html.push('\n');
        } else {
            let count = escaped.chars().take_while(|c| *c == '#').count();
            if (1..=6).contains(&count) && escaped[count..].starts_with(' ') {
                html.push_str(&format!(
                    "<h{count}>{}</h{count}>",
                    escaped[count..].trim_start()
                ));
            } else if !escaped.trim().is_empty() {
                html.push_str(&format!("<p>{escaped}</p>"));
            }
        }
    }
    if code {
        html.push_str("</pre>");
    }
    html.push_str("</body></html>");
    html
}

fn csv_html(text: &str) -> String {
    let mut html = String::from(
        "<!doctype html><html><head><meta charset=\"utf-8\"></head><body><table border=\"1\">",
    );
    let mut chars = text.chars().peekable();
    let mut cell = String::new();
    let mut quoted = false;
    let mut column = 0;
    let mut row = 0;
    html.push_str("<tr>");
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            ',' if !quoted => {
                append_cell(&mut html, &cell, column);
                cell.clear();
                column += 1;
            }
            '\r' | '\n' if !quoted => {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                append_cell(&mut html, &cell, column);
                cell.clear();
                html.push_str("</tr>");
                row += 1;
                if row >= 40 || chars.peek().is_none() {
                    break;
                }
                column = 0;
                html.push_str("<tr>");
            }
            _ => {
                if cell.len() < 512 {
                    cell.push(ch);
                }
            }
        }
    }
    if !cell.is_empty() || column > 0 {
        append_cell(&mut html, &cell, column);
        html.push_str("</tr>");
    }
    html.push_str("</table></body></html>");
    html
}

fn append_cell(html: &mut String, cell: &str, column: usize) {
    if column < 8 {
        let escaped = cell
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        html.push_str(&format!("<td>{escaped}</td>"));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_extensions_and_escapes_markdown() {
        assert!(is_office_document(Path::new("report.DOCX")));
        assert!(is_office_document(Path::new("sheet.csv")));
        assert!(!is_office_document(Path::new("report.pdf")));
        let html = markdown_html("# Title\n<script>&\n```\n<code>\n```");
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("&lt;script&gt;&amp;"));
        assert!(!html.contains("<script>"));
    }
    #[tokio::test]
    #[ignore = "requires LibreOffice and Poppler"]
    async fn converts_text_formats() {
        let dir = tempfile::tempdir().unwrap();
        for (name, content) in [
            ("sample.txt", "Hello world"),
            ("sample.md", "# Heading\nSome text"),
            ("sample.csv", "Name,Value\nExample,42"),
            ("sample.html", "<html><body><h1>Hello</h1></body></html>"),
            ("sample.rtf", r"{\rtf1\ansi Hello world}"),
        ] {
            let path = dir.path().join(name);
            std::fs::write(&path, content).unwrap();
            let result = render(&path, 128).await;
            assert!(
                result.is_ok(),
                "conversion failed for {name}: {:?}",
                result.as_ref().err()
            );
            let png = result.unwrap();
            let image = image::load_from_memory(&png).unwrap();
            assert!(image.width() <= 128 && image.height() <= 128);
        }
    }
}
