use super::*;
use std::{
    collections::BTreeMap,
    sync::{Mutex, OnceLock},
    time::SystemTime,
};

type CacheKey = (String, PathBuf);
pub(super) type Stamp = (
    PathBuf,
    PathBuf,
    u64,
    Option<SystemTime>,
    bool,
    u64,
    i64,
    i64,
);
#[derive(Default)]
struct Cache(Mutex<BTreeMap<CacheKey, ((bool, Vec<Stamp>), ContextIndex)>>);
static CACHE: OnceLock<Cache> = OnceLock::new();

#[cfg(windows)]
fn windows_change_time(path: &Path) -> i64 {
    use std::{ffi::c_void, os::windows::io::AsRawHandle};
    #[repr(C)]
    struct BasicInfo {
        creation: i64,
        access: i64,
        write: i64,
        change: i64,
        attributes: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(
            handle: *mut c_void,
            class: i32,
            info: *mut c_void,
            size: u32,
        ) -> i32;
    }
    let mut info = BasicInfo {
        creation: 0,
        access: 0,
        write: 0,
        change: 0,
        attributes: 0,
    };
    if let Ok(file) = File::open(path) {
        // SAFETY: the live file handle and correctly sized repr(C) FILE_BASIC_INFO
        // output remain valid for the synchronous FileBasicInfo (class 0) query.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                0,
                (&mut info as *mut BasicInfo).cast(),
                std::mem::size_of::<BasicInfo>() as u32,
            )
        } != 0
        {
            return info.change;
        }
    }
    // A filesystem that cannot supply change time cannot produce a warm hit.
    static MISSES: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(i64::MIN);
    MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

pub(super) fn stamps(root: &Path, workspace: &str) -> Result<(bool, Vec<Stamp>), String> {
    let (paths, truncated) = index_paths(root, workspace)?;
    let mut result = Vec::new();
    let mut include = |path: PathBuf, canonical: PathBuf, metadata: std::fs::Metadata| {
        #[cfg(unix)]
        let extra = {
            use std::os::unix::fs::MetadataExt;
            (metadata.ino(), metadata.ctime(), metadata.ctime_nsec())
        };
        #[cfg(windows)]
        let extra = (
            0,
            if metadata.is_file() {
                windows_change_time(&canonical)
            } else {
                0
            },
            0,
        );
        #[cfg(not(any(unix, windows)))]
        let extra = (0, 0, 0);
        result.push((
            path,
            canonical,
            metadata.len(),
            metadata.modified().ok(),
            metadata.permissions().readonly(),
            extra.0,
            extra.1,
            extra.2,
        ));
    };
    include(
        root.to_path_buf(),
        root.to_path_buf(),
        fs::metadata(root).map_err(|e| e.to_string())?,
    );
    for raw in paths {
        let Some(relative) = safe_relative_path(&raw) else {
            continue;
        };
        if is_generated_memory_path(&relative) {
            continue;
        }
        let Ok(path) = fs::canonicalize(root.join(&relative)) else {
            continue;
        };
        if !path.starts_with(root) {
            continue;
        }
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.is_file() {
            include(root.join(relative), path, metadata);
        }
    }
    Ok((truncated, result))
}

fn cached(
    cache: &Cache,
    project_id: &str,
    workspace: &str,
) -> Result<(ContextIndex, usize), String> {
    let root = fs::canonicalize(workspace).map_err(|e| e.to_string())?;
    let key = (project_id.to_owned(), root.clone());
    let inputs = stamps(&root, workspace)?;
    if let Some((previous, index)) = cache
        .0
        .lock()
        .map_err(|_| "Context cache unavailable")?
        .get(&key)
    {
        if previous == &inputs {
            return Ok((index.clone(), 0));
        }
    }
    let (index, reads) = build_index_inputs(project_id, &root, &inputs)?;
    // Do not cache a scan whose input metadata changed while it was running.
    if stamps(&root, workspace)? == inputs {
        let mut entries = cache.0.lock().map_err(|_| "Context cache unavailable")?;
        if entries.len() >= 4 && !entries.contains_key(&key) {
            entries.pop_first();
        }
        entries.insert(key, (inputs, index.clone()));
    }
    Ok((index, reads))
}

pub(super) fn build(project: &str, workspace: &str) -> Result<(ContextIndex, usize), String> {
    cached(CACHE.get_or_init(Cache::default), project, workspace)
}
pub(super) fn invalidate(workspace: &str) {
    if let Ok(root) = fs::canonicalize(workspace) {
        if let Ok(mut entries) = CACHE.get_or_init(Cache::default).0.lock() {
            entries.retain(|(_, path), _| path != &root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_cache_10000_file_benchmark_preserves_content_and_invalidates_edits() {
        let root = std::env::temp_dir().join(format!("cnerd-m8-context-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        for n in 0..10_000 {
            fs::write(
                root.join(format!("file-{n:05}.rs")),
                format!("pub fn symbol_{n}() {{}}\n"),
            )
            .unwrap();
        }
        let workspace = root.to_str().unwrap();
        let cache = Cache::default();
        let start = std::time::Instant::now();
        let (baseline, _) = build_index_uncached("benchmark", workspace).unwrap();
        let baseline_ms = start.elapsed().as_secs_f64() * 1000.0;
        let start = std::time::Instant::now();
        let (cold, cold_reads) = cached(&cache, "benchmark", workspace).unwrap();
        let cold_ms = start.elapsed().as_secs_f64() * 1000.0;
        let start = std::time::Instant::now();
        let (warm, warm_reads) = cached(&cache, "benchmark", workspace).unwrap();
        let warm_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(baseline.revision, cold.revision);
        assert_eq!(cold.revision, warm.revision);
        assert_eq!(
            serde_json::to_value(&cold.files).unwrap(),
            serde_json::to_value(&warm.files).unwrap()
        );
        assert_eq!(cold_reads, 10_000);
        assert_eq!(warm_reads, 0);
        fs::write(root.join("file-00000.rs"), "pub fn changed_symbol() {}\n").unwrap();
        let (edited, reads) = cached(&cache, "benchmark", workspace).unwrap();
        assert_ne!(edited.revision, cold.revision);
        assert_eq!(reads, 10_000);
        fs::remove_file(root.join("file-00001.rs")).unwrap();
        let (deleted, _) = cached(&cache, "benchmark", workspace).unwrap();
        assert_eq!(deleted.total_files, 9999);
        println!(
            "CONTEXT_BENCHMARK {}",
            serde_json::json!({"platform":std::env::consts::OS,"architecture":std::env::consts::ARCH,"files":10000,"uncachedMs":baseline_ms,"cacheColdMs":cold_ms,"cacheWarmMs":warm_ms,"coldFileReads":cold_reads,"warmFileReads":warm_reads})
        );
        fs::remove_dir_all(root).unwrap();
    }
}
