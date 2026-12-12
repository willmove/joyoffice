//! CPU-only layout benchmark. Keep the previous snapshot alive as the editor does.
use joyword_layout::{LayoutCache, LayoutOptions, layout_shared};
use joyword_model::{Document, Paragraph, Path, StoryRef, para_block};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let pages = args.next().as_deref().unwrap_or("1000").parse::<usize>()?;
    let density = args.next().as_deref().unwrap_or("12").parse::<usize>()?;
    let samples = args.next().as_deref().unwrap_or("30").parse::<usize>()?;
    if !(64..=5000).contains(&pages)
        || !(1..=20).contains(&density)
        || !(1..=60).contains(&samples)
        || args.next().is_some()
    {
        return Err("usage: long_edit [pages 64..5000 [paragraphs 1..20 [samples 1..60]]]".into());
    }
    let mut doc = Document::new();
    doc.body.clear();
    for page in 0..pages {
        if page != 0 {
            doc.body
                .push(para_block(Paragraph::with_text("\x0c", Default::default())));
        }
        for line in 0..density {
            doc.body.push(para_block(Paragraph::with_text(
                &format!("第 {} 页 · paragraph {}", page + 1, line + 1),
                Default::default(),
            )));
        }
    }
    let mut cache = LayoutCache::new();
    let opts = LayoutOptions::default();
    let mut snapshot = layout_shared(&doc, &mut cache, &opts);
    if snapshot.pages.len() != pages {
        return Err(format!("expected {pages} pages, got {}", snapshot.pages.len()).into());
    }
    println!("sample,pages,paragraphs_per_page,page,layout_ms");
    for edit in 0..(samples + 6) {
        let page = [0, pages / 2, pages - 1][edit % 3];
        let block = page * (density + 1) + density - 1;
        let path = Path::top(block);
        doc.para_mut(StoryRef::Body, &path)?
            .insert_text(0, "i", &Default::default())?;
        let start = Instant::now();
        let next = layout_shared(&doc, &mut cache, &opts);
        if next.changed_page_from(&snapshot) != Some(page)
            || next.pages.len() != pages
            || next
                .index
                .get(&(StoryRef::Body, path))
                .and_then(|items| items.first())
                .map(|p| p.0)
                != Some(page)
        {
            return Err(format!("edit {} did not retain page geometry", edit + 1).into());
        }
        snapshot = next;
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        if edit >= 6 {
            println!("{},{pages},{density},{},{elapsed:.5}", edit - 5, page + 1);
        }
    }
    Ok(())
}
