//! ECMA-376 Part 1, SpreadsheetML workbook and worksheet extLst / ext extension
//! lists. Only the owner-level list belongs here. Nested lists stay with their owners.
use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(crate) const X14_CONDITIONAL_FORMAT_URI: &str = "{78C0D931-6437-407d-A8EE-F0AAD7539E65}";

type Declarations = BTreeMap<String, String>;

fn invalid(e: impl std::fmt::Display) -> IoError {
    IoError::Xml(format!("extension list: {e}"))
}

fn attrs(e: &BytesStart<'_>) -> Result<Declarations, IoError> {
    let mut result = Declarations::new();
    for a in e.attributes().with_checks(false) {
        let a = a.map_err(invalid)?;
        let key = std::str::from_utf8(a.key.as_ref()).map_err(invalid)?;
        let value = a.normalized_value(quick_xml::XmlVersion::Explicit1_0).map_err(invalid)?;
        if result.insert(key.to_owned(), value.into_owned()).is_some() {
            return Err(invalid("duplicate attribute"));
        }
    }
    Ok(result)
}

fn xml_attrs(attributes: &Declarations) -> String {
    let mut out = String::new();
    for (key, value) in attributes {
        let _ = write!(out, " {key}=\"{}\"", esc_attr(value));
    }
    out
}

fn declaration(key: &str) -> bool {
    key == "xmlns" || key.starts_with("xmlns:")
}

// Extensions emitted by the native writers, or translated to standard data validations.
fn managed(uri: &str, workbook: bool) -> bool {
    let known: &[&str] = if workbook {
        &[CALC_FEATURES_URI, "{D0CA8CA8-9F24-4464-BF8E-62219DCF47F9}"]
    } else {
        &[
            X14_CONDITIONAL_FORMAT_URI,
            // Earlier JoySheet builds wrote this URI for the same x14 data.
            "{78C0D931-6437-407d-A8A1-0F90B4350D7D}",
            "{05C60535-1F16-4fd2-B633-F4F36F0B64E0}",
            "{7E03D99C-DC04-49d9-9315-930204A7B6E9}",
            "{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}",
        ]
    };
    known.iter().any(|k| uri.eq_ignore_ascii_case(k))
}

/// Keep the source payload including whitespace, CDATA and locally shadowed prefixes.
/// Limit the expanded size, since a large set of inherited namespaces can be repeated.
pub(crate) fn collect(bytes: &[u8], workbook: bool, has_list: bool) -> Result<Vec<PreservedXml>, IoError> {
    let data = xml::to_utf8(bytes);
    let text = std::str::from_utf8(&data).map_err(invalid)?;
    let mut reader = Reader::from_str(text);
    let mut root = None;
    let mut scope = None;
    let mut out = Vec::new();
    let mut remaining = MAX_FRAGMENT;
    loop {
        let start = reader.buffer_position() as usize;
        let ev = reader.read_event().map_err(invalid)?;
        let empty = matches!(ev, Event::Empty(_));
        match ev {
            Event::Start(e) | Event::Empty(e) if root.is_none() => {
                let mut attributes = attrs(&e)?;
                let mut ns = Declarations::new();
                attributes.retain(|k, v| {
                    if declaration(k) {
                        ns.insert(k.clone(), v.clone());
                        false
                    } else {
                        k.contains(':')
                    }
                });
                if !attributes.is_empty() {
                    for (k, v) in &ns {
                        if k != "xmlns" && k != "xmlns:r" {
                            attributes.insert(k.clone(), v.clone());
                        }
                    }
                    let xml = xml_attrs(&attributes);
                    remaining = remaining.checked_sub(xml.len()).ok_or_else(|| IoError::TooLarge("root attributes".into()))?;
                    out.push(PreservedXml { slot: "rootAttributes".into(), xml });
                }
                if !has_list || empty {
                    break;
                }
                root = Some(ns);
            }
            Event::Start(e) if scope.is_none() && e.local_name().as_ref() == b"extLst" => {
                let mut ns = root.clone().unwrap_or_default();
                ns.extend(attrs(&e)?.into_iter().filter(|(k, _)| declaration(k)));
                scope = Some(ns);
            }
            Event::Start(e) | Event::Empty(e) if scope.is_some() && e.local_name().as_ref() == b"ext" => {
                let local = attrs(&e)?;
                if !empty {
                    reader.read_to_end(e.name()).map_err(invalid)?;
                }
                if local.get("uri").is_some_and(|u| managed(u, workbook)) {
                    continue;
                }
                let mut inherited = scope.clone().unwrap_or_default();
                // The writer already declares both names on its owner. Keep a local copy
                // for the relationship scanner and for stable second-generation output.
                inherited.entry("xmlns:r".into()).or_insert_with(|| NS_REL.to_owned());
                inherited.retain(|k, _| !local.contains_key(k));
                let add = xml_attrs(&inherited);
                let end = reader.buffer_position() as usize;
                let len = (end - start).saturating_add(add.len());
                remaining = remaining.checked_sub(len).ok_or_else(|| IoError::TooLarge("extension list exceeds 4 MiB".into()))?;
                if out.len() >= MAX_KEPT_PARTS {
                    return Err(IoError::TooLarge("too many extensions".into()));
                }
                let mut fragment = text.get(start..end).ok_or_else(|| invalid("fragment bounds"))?.to_owned();
                let pos = fragment.find('<').ok_or_else(|| invalid("missing start"))? + 1 + e.name().as_ref().len();
                if !fragment.is_char_boundary(pos) {
                    return Err(invalid("invalid qualified name"));
                }
                fragment.insert_str(pos, &add);
                out.push(PreservedXml { slot: "opaqueExt".into(), xml: fragment });
            }
            Event::Start(e) => {
                reader.read_to_end(e.name()).map_err(invalid)?;
            }
            Event::End(_) if scope.is_some() => scope = None,
            Event::Eof | Event::End(_) => break,
            _ => {}
        }
    }
    Ok(out)
}

/// MS-XLSX §2.6.259. Resolve the namespace on the already bounded, self-contained
/// extension, so an unrelated vendor's version element cannot change calculation.
pub(crate) fn compatibility_version(extensions: &[PreservedXml]) -> Option<u32> {
    const NS: &[u8] = b"http://schemas.microsoft.com/office/spreadsheetml/2024/workbookCompatibilityVersion";
    for part in extensions.iter().filter(|part| part.slot == "opaqueExt") {
        let mut reader = quick_xml::NsReader::from_str(&part.xml);
        let mut depth = 0usize;
        while let Ok((ns, event)) = reader.read_resolved_event() {
            match event {
                Event::Start(ref el) | Event::Empty(ref el) => {
                    if depth == 1
                        && el.local_name().as_ref() == b"version"
                        && matches!(ns, quick_xml::name::ResolveResult::Bound(uri) if uri.as_ref() == NS)
                    {
                        return attrs(el).ok()?.get("setVersion")?.trim().parse::<u32>().ok().filter(|v| *v > 0);
                    }
                    if matches!(event, Event::Start(_)) {
                        depth += 1;
                    }
                }
                Event::End(_) => depth = depth.checked_sub(1)?,
                Event::Eof => break,
                _ => {}
            }
        }
    }
    None
}

pub(crate) fn payload(p: Option<&Preserved>, slot: &str) -> String {
    p.into_iter().flat_map(|p| &p.elements).filter(|e| e.slot == slot).map(|e| e.xml.as_str()).collect()
}

pub(super) fn emit(p: &Preserved, ids: &HashMap<String, String>) -> Result<String, IoError> {
    let mut result = String::new();
    for e in &p.elements {
        match e.slot.as_str() {
            "opaqueExt" => result.push_str(&e.xml),
            "linkedExt" => result.push_str(&write::remap(&e.xml, ids).ok_or_else(|| invalid("missing output relationship"))?),
            "blockedExt" => return Err(IoError::Format(e.xml.clone())),
            _ => {}
        }
    }
    Ok(result)
}

/// Scan the actual source and destination packages independently of the imported model.
/// Use sheet names rather than part paths because the writer can renumber worksheets.
/// A repeated URI may occur more than once, so retain multiplicity.
pub fn extension_inventory(bytes: &[u8]) -> Result<BTreeMap<(String, String, [u8; 32]), usize>, IoError> {
    let mut pkg = package::Package::open(bytes)?;
    let book = pkg.rels("")?.into_iter().find(|r| r.kind == "officeDocument" && !r.external).map_or_else(|| "xl/workbook.xml".into(), |r| r.target);
    if !book.to_ascii_lowercase().ends_with(".xml") {
        return Ok(BTreeMap::new());
    }
    let Some(raw) = pkg.read(&book)? else { return Ok(BTreeMap::new()) };
    let root = xml::parse(&raw)?;
    let mut result = BTreeMap::new();
    let mut budget = MAX_KEPT_TOTAL;
    let mut scan = |label: &str, bytes: &[u8], workbook: bool| -> Result<(), IoError> {
        for entry in collect(bytes, workbook, true)? {
            budget =
                budget.checked_sub(label.len().saturating_add(entry.xml.len())).ok_or_else(|| IoError::TooLarge("extension inventory".into()))?;
            let (key, normalized) = if entry.slot == "rootAttributes" {
                (entry.slot, entry.xml)
            } else {
                let uri = xml::parse(entry.xml.as_bytes())?.attr("uri").unwrap_or_default().to_owned();
                // Relationships receive new part-local ids during save. Package
                // validation checks targets; compare payload independently of ids.
                let normalized =
                    read::map_rel_ids(&entry.xml, &mut |_| Some("relationship".into())).ok_or_else(|| invalid("extension attributes"))?;
                (uri, normalized)
            };
            *result.entry((label.to_owned(), key, Sha256::digest(normalized.as_bytes()).into())).or_insert(0) += 1;
        }
        Ok(())
    };
    scan("workbook", &raw, true)?;
    drop(raw);
    let rels: HashMap<_, _> = pkg.rels(&book)?.into_iter().filter(|r| r.kind == "worksheet" && !r.external).map(|r| (r.id, r.target)).collect();
    for sheet in root.child("sheets").into_iter().flat_map(|s| s.kids("sheet")) {
        if let Some(path) = sheet.attr("id").and_then(|id| rels.get(id))
            && let Some(bytes) = pkg.read(path)?
        {
            scan(&format!("sheet {}", sheet.attr("name").unwrap_or(path)), &bytes, false)?;
        }
    }
    Ok(result)
}
