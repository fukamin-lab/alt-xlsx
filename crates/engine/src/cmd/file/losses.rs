//! What saving the workbook would lose: the notice an interactive save asks about first, and the
//! `warnings` of a programmatic one.

use serde_json::{Value as Json, json};

use super::{Result, Session, str_param};
use crate::io::FileKind;

/// Sheet names a warning spells out before it only counts the rest.
const MAX_NAMES: usize = 10;

/// What a save would lose. Equal when the same sheets lose something, whatever they are called or
/// wherever they are, so agreeing to a loss is agreeing to exactly these sheets; the messages name
/// only some of them.
#[derive(Clone, Debug, Default)]
pub struct SaveLosses {
    /// The sheets left out of whole-workbook printing: their identity and name, in tab order.
    details: std::collections::BTreeSet<String>,
    excluded: Vec<(u64, String)>,
}

impl PartialEq for SaveLosses {
    fn eq(&self, other: &SaveLosses) -> bool {
        let sheets = |l: &SaveLosses| l.excluded.iter().map(|(uid, _)| *uid).collect::<std::collections::BTreeSet<_>>();
        self.details == other.details && sheets(self) == sheets(other)
    }
}

impl SaveLosses {
    pub fn is_empty(&self) -> bool {
        self.details.is_empty() && self.excluded.is_empty()
    }

    /// What to tell the user, one message for each kind of loss.
    pub fn messages(&self) -> Vec<String> {
        let mut messages: Vec<_> = self.details.iter().map(|d| format!("この形式で保存すると失われます。{d}")).collect();
        if self.excluded.is_empty() {
            return messages;
        }
        let mut list = self.excluded.iter().take(MAX_NAMES).map(|(_, name)| name.as_str()).collect::<Vec<_>>().join(", ");
        if let Some(more) = self.excluded.len().checked_sub(MAX_NAMES).filter(|n| *n > 0) {
            list.push_str(&format!(" (and {more} more)"));
        }
        messages.push(format!(
            "An .xlsx file can't keep that a sheet is left out of whole-workbook printing. Once the file is opened again, these sheets print with the others: {list}. A Alt-Xlsx workbook (.json) keeps it."
        ));
        messages
    }
}

/// What the save command `id` (`file.save`, `file.saveAs`) with these params would lose; nothing
/// when the format keeps everything, and when the command would ask for a file first (Save As
/// with no path always does, so nothing is known about what it writes). CSV and HTML are copies
/// that never become the workbook's file, so only the .xlsx family is asked about.
pub fn save_losses(s: &Session, id: &str, p: &Json) -> SaveLosses {
    let Some(d) = s.active() else { return SaveLosses::default() };
    let own = d.path.as_deref().filter(|_| id != "file.saveAs");
    let Some(path) = str_param(p, "path").or(own) else { return SaveLosses::default() };
    if super::save_kind(d, path) == Some(FileKind::Xlsx) { xlsx_losses(&d.wb) } else { SaveLosses::default() }
}

/// What encoding the active workbook as .xlsx (a download) would lose.
pub fn xlsx_save_losses(s: &Session) -> SaveLosses {
    s.active().map(|d| xlsx_losses(&d.wb)).unwrap_or_default()
}

fn xlsx_losses(wb: &alt_xlsx_model::Workbook) -> SaveLosses {
    let mut details = wb.xlsx_losses.clone();
    for sheet in &wb.sheets {
        if !sheet.slicers.is_empty() {
            details.insert(format!("「{}」のスライサー（{}件）", sheet.name, sheet.slicers.len()));
        }
        if sheet.shapes.iter().any(|s| matches!(s.kind, alt_xlsx_model::ShapeKind::Icon)) {
            details.insert(format!("「{}」のアイコンの絵柄（名前入りの四角形に変換）", sheet.name));
        }
    }
    for (uid, id) in alt_xlsx_xlsx::rebuilt_charts(wb) {
        details.insert(format!("シート {uid} のグラフ {id} の元の軸目盛、誤差範囲、要素ごとの書式など"));
    }
    SaveLosses { details, excluded: wb.sheets.iter().filter(|sh| sh.print.excluded).map(|sh| (sh.uid.get(), sh.name.clone())).collect() }
}

/// Runs a save and adds what it lost to the result as `warnings`. A save with no loss, and one
/// that only asked for a file, return what they did before.
pub(super) fn reported(s: &mut Session, id: &str, p: &Json, save: fn(&mut Session, &Json) -> Result<Json>) -> Result<Json> {
    let losses = save_losses(s, id, p);
    with_warnings(save(s, p)?, losses)
}

/// [`reported`] for `file.saveBytes`, whose format is named instead of a path.
pub(super) fn reported_bytes(s: &mut Session, p: &Json, save: fn(&mut Session, &Json) -> Result<Json>) -> Result<Json> {
    let name = format!("Book.{}", str_param(p, "format").unwrap_or("xlsx"));
    let losses = if FileKind::from_path(&name) == Some(FileKind::Xlsx) { xlsx_losses(&s.doc()?.wb) } else { SaveLosses::default() };
    with_warnings(save(s, p)?, losses)
}

fn with_warnings(mut r: Json, losses: SaveLosses) -> Result<Json> {
    if let Some(o) = r.as_object_mut().filter(|_| !losses.is_empty()) {
        o.insert("warnings".into(), json!(losses.messages()));
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alt_xlsx_model::{Anchor, Shape, ShapeKind, Slicer, Workbook};
    use alt_xlsx_xlsx::{read_xlsx, write_xlsx};
    use std::io::{Cursor, Read, Write};

    // Synthetic workbooks generated here from our own writer.
    fn open(wb: &Workbook) -> Workbook {
        read_xlsx(&write_xlsx(wb).unwrap()).unwrap().0
    }
    fn check(wb: &Workbook, expected: &str) -> Workbook {
        let messages = xlsx_losses(wb).messages();
        assert!(messages.iter().any(|m| m.contains(expected)), "{expected}: {messages:?}");
        open(wb)
    }
    fn icon() -> Shape {
        Shape {
            id: 1,
            kind: ShapeKind::Icon,
            anchor: Anchor { width: 80., height: 50., ..Default::default() },
            fill: Default::default(),
            line: Default::default(),
            text: "star".into(),
            format: Default::default(),
            rotation: 0.,
            math: Default::default(),
        }
    }
    #[test]
    fn slicer_before_save() {
        let mut wb = open(&Workbook::new());
        wb.sheet_mut(0).unwrap().slicers.push(Slicer {
            id: 1,
            table: "Sales".into(),
            column: "City".into(),
            caption: "City".into(),
            anchor: Default::default(),
            selected: None,
            columns: 1,
        });
        assert!(check(&wb, "スライサー").sheets[0].slicers.is_empty());
    }
    #[test]
    fn icon_before_save() {
        let mut wb = open(&Workbook::new());
        wb.sheet_mut(0).unwrap().shapes.push(icon());
        assert_eq!(check(&wb, "アイコン").sheets[0].shapes[0].kind, ShapeKind::Rectangle);
    }
    fn imported(edit: impl Fn(&str, String) -> String) -> Workbook {
        let mut wb = Workbook::new();
        wb.sheet_mut(0).unwrap().shapes.push(icon());
        let mut src = zip::ZipArchive::new(Cursor::new(write_xlsx(&wb).unwrap())).unwrap();
        let mut dst = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..src.len() {
            let mut f = src.by_index(i).unwrap();
            let name = f.name().unwrap().into_owned();
            dst.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name.ends_with(".xml") {
                data = edit(&name, String::from_utf8(data).unwrap()).into_bytes();
            }
            dst.write_all(&data).unwrap();
        }
        read_xlsx(&dst.finish().unwrap().into_inner()).unwrap().0
    }
    fn sheet(extra: &str) -> Workbook {
        imported(|name, s| if name.ends_with("/sheet1.xml") { s.replace("</worksheet>", &format!("{extra}</worksheet>")) } else { s })
    }
    #[test]
    fn runs_before_save() {
        let wb = imported(|name, s| {
            if name.ends_with("/sheet1.xml") {
                let rows =
                    r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><r><rPr><b/></rPr><t>A</t></r><r><t>B</t></r></is></c></row></sheetData>"#;
                s.replace("<sheetData/>", rows).replace("<sheetData></sheetData>", rows)
            } else {
                s
            }
        });
        check(&wb, "部分書式");
    }
    #[test]
    fn excel_filters_before_save() {
        let wb = sheet(r#"<extLst><ext uri="x"><slicerList/></ext><ext uri="y"><timelineRefs/></ext></extLst>"#);
        check(&wb, "スライサー");
        check(&wb, "タイムライン");
    }
    #[test]
    fn geometry_before_save() {
        let wb = imported(|_, s| s.replace("prst=\"rect\"", "prst=\"pentagon\""));
        check(&wb, "輪郭");
    }
    #[test]
    fn grouped_and_diagram_before_save() {
        for (xml, label) in [
            ("<xdr:grpSp/>", "グループ"),
            (r#"<xdr:graphicFrame><a:graphic><a:graphicData uri="diagram"/></a:graphic></xdr:graphicFrame>"#, "SmartArt"),
        ] {
            let wb = imported(|name, s| {
                if name.contains("/drawings/") {
                    {
                        let (before, tail) = s.split_once("<xdr:sp ").unwrap();
                        let (_, after) = tail.split_once("</xdr:sp>").unwrap();
                        format!("{before}{xml}{after}")
                    }
                } else {
                    s
                }
            });
            check(&wb, label);
        }
    }
    #[test]
    fn edited_chart_before_save() {
        let mut s = Session::new();
        s.new_workbook();
        s.execute("range.setValues", json!({"range":"A1","values":[[1],[2],[3]]})).unwrap();
        s.execute("insert.chart", json!({"range":"A1:A3","type":"line"})).unwrap();
        let mut wb = open(&s.doc().unwrap().wb);
        assert!(xlsx_losses(&wb).is_empty());
        wb.sheet_mut(0).unwrap().charts[0].title = Some("Updated".into());
        assert_eq!(check(&wb, "誤差範囲").sheets[0].charts[0].title.as_deref(), Some("Updated"));
    }
    #[test]
    fn sheet_settings_before_save() {
        let wb = sheet("<scenarios/><customSheetViews/><ignoredErrors/>");
        for label in ["シナリオ", "ビュー", "エラー"] {
            check(&wb, label);
        }
    }
}
