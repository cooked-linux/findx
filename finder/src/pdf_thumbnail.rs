//! First-page PDF thumbnail rendering and bounded in-memory caching.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime};

use lru::LruCache;
use parking_lot::Mutex;
use tokio::io::AsyncReadExt;
use tokio::sync::{Semaphore, oneshot};

const MAX_EDGE: u32 = 512;
const TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfThumbnailError {
    InvalidFile,
    PasswordProtected,
    Timeout,
    RendererUnavailable,
    RenderFailed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
    edge: u32,
    office: bool,
}

type CachedPreview = Result<Arc<Vec<u8>>, PdfThumbnailError>;

struct Service {
    runtime: tokio::runtime::Runtime,
    permits: Arc<Semaphore>,
    office_permits: Arc<Semaphore>,
    cache: Arc<Mutex<LruCache<CacheKey, CachedPreview>>>,
}

impl Service {
    fn global() -> Option<&'static Self> {
        static SERVICE: OnceLock<Option<Service>> = OnceLock::new();
        SERVICE
            .get_or_init(|| {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .ok()?;
                Some(Self {
                    runtime,
                    permits: Arc::new(Semaphore::new(3)),
                    office_permits: Arc::new(Semaphore::new(2)),
                    cache: Arc::new(Mutex::new(LruCache::new(NonZeroUsize::new(128)?))),
                })
            })
            .as_ref()
    }
}

/// Dropping the receiver cancels queued or active work.
pub fn request(
    path: PathBuf,
    edge: u32,
) -> Option<oneshot::Receiver<Result<Arc<Vec<u8>>, PdfThumbnailError>>> {
    request_kind(path, edge, false)
}

pub(crate) fn request_kind(
    path: PathBuf,
    edge: u32,
    office: bool,
) -> Option<oneshot::Receiver<Result<Arc<Vec<u8>>, PdfThumbnailError>>> {
    let service = Service::global()?;
    let permits = if office {
        service.office_permits.clone()
    } else {
        service.permits.clone()
    };
    let cache = service.cache.clone();
    let (mut sender, receiver) = oneshot::channel();
    service.runtime.spawn(async move {
        let work = async {
            let metadata = tokio::fs::metadata(&path)
                .await
                .map_err(|_| PdfThumbnailError::InvalidFile)?;
            if !metadata.is_file() || metadata.len() == 0 {
                return Err(PdfThumbnailError::InvalidFile);
            }
            let key = CacheKey {
                path: path.clone(),
                size: metadata.len(),
                modified: metadata
                    .modified()
                    .map_err(|_| PdfThumbnailError::InvalidFile)?,
                edge: edge.clamp(1, MAX_EDGE),
                office,
            };
            if let Some(bytes) = cache.lock().get(&key).cloned() {
                return bytes;
            }
            let _permit = permits
                .acquire()
                .await
                .map_err(|_| PdfThumbnailError::Cancelled)?;
            // Another request may have completed while this one waited.
            if let Some(bytes) = cache.lock().get(&key).cloned() {
                return bytes;
            }
            let rendered = if office {
                crate::office_thumbnail::render(&path, key.edge).await
            } else {
                render(&path, key.edge).await
            }
            .map(Arc::new);
            // Do not cache a file that changed during rendering.
            let current = tokio::fs::metadata(&path)
                .await
                .map_err(|_| PdfThumbnailError::InvalidFile)?;
            if current.len() != key.size || current.modified().ok() != Some(key.modified) {
                return Err(PdfThumbnailError::InvalidFile);
            }
            if !matches!(
                rendered,
                Err(PdfThumbnailError::RendererUnavailable | PdfThumbnailError::Cancelled)
            ) {
                cache.lock().put(key, rendered.clone());
            }
            rendered
        };
        tokio::select! {
            () = sender.closed() => {},
            result = work => { let _ = sender.send(result); }
        }
    });
    Some(receiver)
}

pub(crate) async fn render(path: &Path, edge: u32) -> Result<Vec<u8>, PdfThumbnailError> {
    let work = async {
        let mut file = tokio::fs::File::open(path)
            .await
            .map_err(|_| PdfThumbnailError::InvalidFile)?;
        let mut magic = [0; 5];
        file.read_exact(&mut magic)
            .await
            .map_err(|_| PdfThumbnailError::InvalidFile)?;
        if &magic != b"%PDF-" {
            return Err(PdfThumbnailError::InvalidFile);
        }
        let absolute = tokio::fs::canonicalize(path)
            .await
            .map_err(|_| PdfThumbnailError::InvalidFile)?;
        // Poppler applies the page's native rotation and paints a white background.
        let mut command = tokio::process::Command::new("pdftoppm");
        command
            .kill_on_drop(true)
            .args([
                "-f",
                "1",
                "-l",
                "1",
                "-singlefile",
                "-cropbox",
                "-scale-to",
                &edge.to_string(),
                "-png",
            ])
            .arg(absolute)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let output = command
            .output()
            .await
            .map_err(|_| PdfThumbnailError::RendererUnavailable)?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
            return Err(
                if message.contains("password") || message.contains("encrypted") {
                    PdfThumbnailError::PasswordProtected
                } else {
                    PdfThumbnailError::RenderFailed
                },
            );
        }
        if !output.stdout.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(PdfThumbnailError::RenderFailed);
        }
        Ok(output.stdout)
    };
    tokio::time::timeout(TIMEOUT, work)
        .await
        .map_err(|_| PdfThumbnailError::Timeout)?
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_empty_and_false_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.pdf");
        std::fs::write(&path, []).unwrap();
        assert_eq!(
            render(&path, 128).await,
            Err(PdfThumbnailError::InvalidFile)
        );
        std::fs::write(&path, b"not a PDF").unwrap();
        assert_eq!(
            render(&path, 128).await,
            Err(PdfThumbnailError::InvalidFile)
        );
    }

    #[test]
    fn cache_key_tracks_file_changes_and_resolution() {
        let key = CacheKey {
            path: "a.pdf".into(),
            size: 10,
            modified: SystemTime::UNIX_EPOCH,
            edge: 128,
            office: false,
        };
        let mut changed = key.clone();
        changed.size = 11;
        assert_ne!(key, changed);
        changed = key.clone();
        changed.modified += Duration::from_nanos(1);
        assert_ne!(key, changed);
        changed = key.clone();
        changed.edge = 256;
        assert_ne!(key, changed);
    }
    fn fixture(rotation: u16) -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_string(),
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /CropBox [10 20 110 220] /Rotate {rotation} /Resources << >> /Contents 5 0 R >>"),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << >> /Contents 6 0 R >>".to_string(),
            "<< /Length 24 >>\nstream\n1 0 0 rg 0 0 300 400 re f\nendstream".to_string(),
            "<< /Length 24 >>\nstream\n0 0 1 rg 0 0 300 400 re f\nendstream".to_string(),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, object).as_bytes());
        }
        let xref = pdf.len();
        pdf.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
        );
        for offset in offsets {
            pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        pdf
    }

    #[tokio::test]
    async fn renders_only_first_crop_with_native_rotation() {
        if std::process::Command::new("pdftoppm")
            .arg("-v")
            .output()
            .is_err()
        {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pages.pdf");
        for (rotation, expected) in [
            (0, (128, 256)),
            (90, (256, 128)),
            (180, (128, 256)),
            (270, (256, 128)),
        ] {
            std::fs::write(&path, fixture(rotation)).unwrap();
            let bytes = render(&path, 256).await.unwrap();
            let image = image::load_from_memory(&bytes).unwrap().to_rgba8();
            assert_eq!(image.dimensions(), expected);
            let pixel = image.get_pixel(image.width() / 2, image.height() / 2);
            assert!(pixel[0] > 240 && pixel[2] < 10);
        }
    }

    #[tokio::test]
    async fn corrupt_pdf_is_a_render_failure() {
        if std::process::Command::new("pdftoppm")
            .arg("-v")
            .output()
            .is_err()
        {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.pdf");
        std::fs::write(&path, b"%PDF-1.7\ntruncated").unwrap();
        assert_eq!(
            render(&path, 128).await,
            Err(PdfThumbnailError::RenderFailed)
        );
    }
    #[tokio::test]
    async fn refreshes_overwritten_and_renamed_files() {
        if std::process::Command::new("pdftoppm")
            .arg("-v")
            .output()
            .is_err()
        {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("original.pdf");
        std::fs::write(&path, fixture(0)).unwrap();
        let first = request(path.clone(), 128).unwrap().await.unwrap().unwrap();
        let cached = request(path.clone(), 128).unwrap().await.unwrap().unwrap();
        assert!(Arc::ptr_eq(&first, &cached));
        std::fs::write(&path, fixture(90)).unwrap();
        let modified = request(path.clone(), 128).unwrap().await.unwrap().unwrap();
        let image = image::load_from_memory(&modified).unwrap();
        assert!(image.width() > image.height());
        let renamed = dir.path().join("renamed.pdf");
        std::fs::rename(&path, &renamed).unwrap();
        assert!(request(path, 128).unwrap().await.unwrap().is_err());
        let renamed_bytes = request(renamed, 128).unwrap().await.unwrap().unwrap();
        assert!(!Arc::ptr_eq(&modified, &renamed_bytes));
    }
}
