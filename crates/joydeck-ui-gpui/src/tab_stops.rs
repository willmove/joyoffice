//! Explicit tab stops are a single sorted DrawingML list, independent of defTabSz.
use super::*;
use joydeck_model::text::{ParaProps, TabStop};
use joyoffice_ui::UiLocale;

const ALIGNMENTS: [&str; 4] = ["l", "ctr", "r", "dec"];

fn fields(p: &ParaProps) -> [String; 5] {
    let mut values = std::array::from_fn(|_| String::new());
    if let Some(interval) = p.default_tab {
        values[0] = interval.to_string();
    }
    for stop in p.tabs.iter().flatten() {
        if let Some(i) = ALIGNMENTS.iter().position(|a| *a == stop.align) {
            let field = &mut values[i + 1];
            if !field.is_empty() {
                field.push_str(", ");
            }
            field.push_str(&stop.pos.to_string());
        }
    }
    values
}

#[derive(Default)]
struct Changes {
    interval: Option<f64>,
    stops: Option<Vec<TabStop>>,
}

impl Changes {
    fn parse(locale: UiLocale, old: &[String; 5], new: &[String]) -> Result<Self, String> {
        let mut changes = Self::default();
        if old[0] != new[0] {
            changes.interval = paragraph_ui::optional_number(locale, &new[0], 1.01, 4000.)?;
        }
        if old[1..] == new[1..] {
            return Ok(changes);
        }
        let mut stops = Vec::new();
        for (alignment, list) in ALIGNMENTS.into_iter().zip(&new[1..]) {
            if !list.trim().is_empty()
                && list
                    .split([',', '，', ';', '；'])
                    .any(|v| v.trim().is_empty())
            {
                return Err(crate::l10n::t(locale, "para.err_number").into());
            }
            for value in list
                .split([',', '，', ';', '；'])
                .flat_map(str::split_whitespace)
            {
                if stops.len() == 64 {
                    return Err(crate::l10n::t(locale, "tabs.limit").into());
                }
                let pos = paragraph_ui::optional_number(locale, value, 0., 4000.)?
                    .ok_or(crate::l10n::t(locale, "para.err_number"))?;
                stops.push(TabStop {
                    pos,
                    align: alignment.into(),
                });
            }
        }
        stops.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        // Stop positions closer than one EMU can collide on PPTX output.
        if stops
            .windows(2)
            .any(|s| (s[0].pos * 12700.).round() == (s[1].pos * 12700.).round())
        {
            return Err(crate::l10n::t(locale, "tabs.duplicate").into());
        }
        changes.stops = Some(stops);
        Ok(changes)
    }

    fn apply(&self, p: &mut ParaProps) {
        if let Some(interval) = self.interval {
            p.default_tab = Some(interval);
        }
        if self.stops.is_some() {
            p.tabs.clone_from(&self.stops);
        }
    }
}

impl Viewer {
    pub(super) fn tab_stops_dialog(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let state = self.formatting();
        let original = fields(&state.para);
        let page = self.page;
        let targets = self.format_targets();
        let selection = self.inline.as_ref().map(|i| i.draft.selection.clone());
        let title = if state.mixed.contains("tabs") {
            "tabs.mixed"
        } else {
            "tabs.title"
        };
        self.fields_dialog(
            self.t(title),
            [
                "tabs.interval",
                "tabs.left",
                "tabs.center",
                "tabs.right",
                "tabs.decimal",
            ]
            .into_iter()
            .zip(original.clone())
            .map(|(key, value)| (self.t(key), value))
            .collect(),
            w,
            cx,
            move |s, values, w, cx| {
                if s.page != page
                    || s.format_targets() != targets
                    || s.inline.as_ref().map(|i| i.draft.selection.clone()) != selection
                {
                    return Err(s.t("text_layout.err_shape_changed").into());
                }
                let changes = Changes::parse(s.locale, &original, &values)?;
                if changes.interval.is_some() || changes.stops.is_some() {
                    s.try_format_drafts(
                        |draft| {
                            let rows = match &selection {
                                Some(range) => joydeck_engine::formatting::paragraphs(
                                    &draft.body,
                                    range.clone(),
                                )?,
                                None => 0..draft.body.paragraphs.len(),
                            };
                            for p in &mut draft.body.paragraphs[rows] {
                                changes.apply(&mut p.props);
                            }
                            Ok(())
                        },
                        w,
                        cx,
                    )?;
                }
                Ok(())
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Changes, ParaProps, TabStop, UiLocale, fields};

    #[test]
    fn tab_positions_are_sorted_and_can_be_explicitly_cleared() -> Result<(), String> {
        let mut p = ParaProps::default();
        let empty = fields(&p);
        let values = ["36", "144，18", "54.5", "108", "72"].map(String::from);
        Changes::parse(UiLocale::ZhCn, &empty, &values)?.apply(&mut p);
        let tabs = p.tabs.as_ref().ok_or("expected custom tabs")?;
        assert_eq!(
            tabs.iter().map(|t| t.align.as_str()).collect::<Vec<_>>(),
            ["l", "ctr", "dec", "r", "l"]
        );
        assert_eq!(fields(&p)[1], "18, 144");
        Changes::parse(UiLocale::ZhCn, &fields(&p), &empty)?.apply(&mut p);
        assert_eq!(p.tabs, Some(vec![]));
        assert_eq!(p.default_tab, Some(36.));
        Ok(())
    }

    #[test]
    fn changing_only_the_interval_keeps_mixed_stops() -> Result<(), String> {
        let mut p = ParaProps {
            tabs: Some(vec![TabStop {
                pos: 12.,
                align: "dec".into(),
            }]),
            ..Default::default()
        };
        let blank = fields(&ParaProps::default());
        let mut values = blank.clone();
        values[0] = "48".to_owned();
        Changes::parse(UiLocale::En, &blank, &values)?.apply(&mut p);
        assert_eq!(fields(&p)[4], "12");
        assert_eq!(p.default_tab, Some(48.));
        Ok(())
    }

    #[test]
    fn invalid_or_ambiguous_stops_are_rejected_before_dispatch() {
        let blank = fields(&ParaProps::default());
        for value in ["NaN", "-2", "4001", "36.00001", "oops", ","] {
            let mut values = blank.clone();
            values[1] = "36".into();
            values[2] = value.into();
            assert!(
                Changes::parse(UiLocale::En, &blank, &values).is_err(),
                "{value}"
            );
        }
        let mut values = blank.clone();
        values[1] = (0..65).map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        assert!(Changes::parse(UiLocale::En, &blank, &values).is_err());
    }
}
