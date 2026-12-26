//! cargo run --example corpus --release --locked -- urls.txt html_dir threads output.tsv [start end_exclusive]
//! Each URL line i (starting at zero) corresponds to i.gz or, if absent, i.html.
//! Lengths count Unicode scalar values. Compare TSV rows by
//! index, ignoring parse_ns. Hashes are for comparisons within the same build.
use emalpha_newspaper::parse_with_url;
use std::{
    collections::BTreeMap,
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, BufRead, BufReader, BufWriter, Read, Write},
    num::NonZeroUsize,
    path::Path,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Stats {
    counts: BTreeMap<&'static str, usize>,
    parse: Duration,
}

fn read_page(index: usize, dir: &Path) -> io::Result<Vec<u8>> {
    let file = match fs::File::open(dir.join(format!("{index}.gz"))) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return fs::read(dir.join(format!("{index}.html")));
        }
        Err(err) => return Err(err),
    };
    let mut bytes = Vec::new();
    flate2::read::MultiGzDecoder::new(file).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn process(index: usize, url: &str, dir: &Path) -> (&'static str, String, Duration) {
    let failed = |status| (status, "\t0\t\t\t\t".to_owned(), Duration::ZERO);
    let bytes = match read_page(index, dir) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return failed("missing"),
        Err(err) => {
            eprintln!("index {index}: {err}");
            return failed("read_error");
        }
    };
    let Ok(html) = std::str::from_utf8(&bytes) else {
        return failed("invalid_utf8");
    };
    let start = Instant::now();
    let article = parse_with_url(html, url.trim(), "");
    let elapsed = start.elapsed();
    let status = if article.text.is_empty() {
        "empty"
    } else {
        "ok"
    };
    let mut hash = DefaultHasher::new();
    (
        &article.title,
        &article.text,
        article.dates,
        &article.publish_date,
        article.language,
        article.meta_lang,
    )
        .hash(&mut hash);
    let mut body = DefaultHasher::new();
    article.text.hash(&mut body);
    let fields = format!(
        "{:016x}\t{}\t{}\t{}\t{:016x}\t{}",
        hash.finish(),
        elapsed.as_nanos(),
        article.text.chars().count(),
        article.title.chars().count(),
        body.finish(),
        u8::from(article.publish_date.is_some())
    );
    (status, fields, elapsed)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    let [_, urls, dir, workers, output, range @ ..] = args.as_slice() else {
        return Err(
            "usage: corpus urls.txt html_dir threads output.tsv [start end_exclusive]".into(),
        );
    };
    let workers = workers.parse::<NonZeroUsize>()?.get();
    let (first, end) = match range {
        [] => (0, usize::MAX),
        [first, end] => (first.parse()?, end.parse()?),
        _ => return Err("expected both start and end_exclusive".into()),
    };
    if first >= end {
        return Err("start must precede end_exclusive".into());
    }
    let dir = Path::new(dir);
    fs::read_dir(dir)?;
    let lines = Mutex::new(
        BufReader::new(fs::File::open(urls)?)
            .lines()
            .enumerate()
            .take(end)
            .skip(first),
    );
    let mut writer = BufWriter::new(fs::File::create_new(output)?);
    writeln!(
        writer,
        "index\tstatus\thash\tparse_ns\tbody_chars\ttitle_chars\tbody_hash\thas_date"
    )?;
    let results = Mutex::new((writer, Stats::default()));
    let start = Instant::now();
    let run = || -> io::Result<()> {
        loop {
            let next = lines.lock().unwrap().next();
            let Some((index, url)) = next else {
                return Ok(());
            };
            let (status, fields, elapsed) = process(index, &url?, dir);
            let mut results = results.lock().unwrap();
            let (writer, stats) = &mut *results;
            writeln!(writer, "{index}\t{status}\t{fields}")?;
            *stats.counts.entry(status).or_default() += 1;
            stats.parse += elapsed;
        }
    };
    thread::scope(|scope| -> io::Result<()> {
        let mut handles = Vec::new();
        for _ in 0..workers {
            handles.push(thread::Builder::new().spawn_scoped(scope, run)?);
        }
        for handle in handles {
            handle
                .join()
                .map_err(|_| io::Error::other("worker panicked"))??;
        }
        Ok(())
    })?;
    let (mut writer, stats) = results.into_inner().unwrap();
    writer.flush()?;
    let wall = start.elapsed().as_secs_f64();
    let count = |key| stats.counts.get(key).copied().unwrap_or_default();
    let parsed = count("ok") + count("empty");
    println!("workers={workers} parsed={parsed} missing={} wall_s={wall:.6} sum_parse_s={:.6} pages_per_s={:.2} statuses={:?}",
        count("missing"), stats.parse.as_secs_f64(), parsed as f64 / wall, stats.counts);
    Ok(())
}
